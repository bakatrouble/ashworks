# ast-grep rules for the arena migration

Companion tooling for the FLEX-396 arena migration
(`docs/workflow/flex-396-arena-design.md`). The syn-based
source scan in `crates/ffdec-lib/tests/unit/arena_scan_test.rs`
remains the authoritative completeness gate; these rules are
the fast, editor-friendly mirror used to find and rewrite the
mechanical sites during the migration.

The `ast-grep` binary (0.51) is expected on PATH
(`cargo install ast-grep` or the release binary). The old
`sg` alias is deprecated; use `ast-grep`.

## Rules learned from the official docs

From the rust-analyzer book (Structural Search and Replace)
and the ast-grep rule-config guide, the parts that apply
to this migration:

1. SSR syntax is `<search> ==>> <replace>`. A `$<name>`
   placeholder matches any AST node (expression, type,
   path, pattern, item) and `$<name>` in the replacement
   re-inserts the matched node. Placeholders can carry
   constraints: `${<name>:kind(literal)}`, negated with
   `not(...)`.
2. SSR paths must resolve in the invocation context.
   Search paths match by resolved item even if written
   differently; replacement paths are rendered per match
   context. Inherent method calls should be written in
   UFCS form: `foo::Bar::baz($s, $a)` matches `$s.baz($a)`.
3. The `rust-analyzer ssr` CLI (1.100.0) takes ONLY rule
   arguments — one quoted rule per arg, no `--`, no file
   paths (extra args are parsed as more rules, hence the
   `Cannot find delimiter '==>>'` errors recorded below).
   It loads the Cargo workspace of the CWD and rewrites
   all matches in place (whole workspace; selection
   scoping exists only in the editor). Run it from the
   worktree root and review the diff afterwards:
   `rust-analyzer ssr 'GraphTargetItem::clone_box($a) ==>> crate::graph::item_arena::clone_id($a)'`.
4. ast-grep pattern objects parse patterns that do not
   parse alone (bare types are ERROR nodes as patterns):
   `pattern: {context: 'fn f(x: Box<dyn GraphTargetItem>) {}', selector: generic_type}`
   — `context` supplies surrounding code so the pattern
   parses as a type, `selector` picks the sub-syntax node
   kind that is the actual matcher (`strictness` optional).
   Typed patterns normally parse with this form.
5. ast-grep atomic rules compose: `kind:` selects the
   tree-sitter node, `regex:` (Rust regex; anchor `^`/`$`
   for whole-node text) filters its text; relational
   rules (`inside`, `has`, `follows`, `precedes`, with
   `stopBy: end` to reach ancestors) and composite
   `all`/`any`/`not` gate the match by surroundings —
   e.g. excluding trait return types via
   `not: {inside: {pattern: 'fn return_type(&self) -> ...'}}`.
   `ast-grep scan -r <rule> -U <path>` applies the rule's
   `fix:` without confirmation.

## Layout

- `sgconfig.yml` — project config (`ruleDirs: [rules]`).
- `rules/arena-*.yml` — lint rules mirroring the syn scan
  patterns: `dyn GraphTargetItem`, `dyn GraphSourceItem`,
  `clone_box` calls/definitions, `impl Clone` and
  `#[derive(Clone)]` on item types.
- `rules/rewrite-*.yml` — rewrite rules (`fix:`) for the
  recurring mechanical transforms. The `fix` field is used
  by editor code actions; on the CLI, apply the same
  pattern/replacement pair with `ast-grep run` (below).

## Lint scan

From the repo root:

```bash
ast-grep scan -c scripts/ast-grep/sgconfig.yml crates/ffdec-lib/src
# machine-readable:
ast-grep scan -c scripts/ast-grep/sgconfig.yml crates/ffdec-lib/src --json=compact
```

Notes on counts vs the syn scan:

- The `dynamic_type` rules also match inside the exempt
  store module `graph/item_arena.rs` (a few dozen hits);
  subtract that file when comparing totals.
- `arena-item-clone-derive` matches every
  `#[derive(... Clone ...)]` attribute, including
  non-item structs. The syn scan only counts item types
  and stays authoritative.

## Ad-hoc rewrites

`ast-grep run` pattern/replacement pairs (add `-U` to apply
without confirmation; drop it for an interactive diff):

```bash
# ActionItemBase::with_value takes Option<ItemId> now:
ast-grep run -l rust -U \
  -p 'ActionItemBase::with_value($A, $B, $C, Some($X))' \
  -r 'ActionItemBase::with_value($A, $B, $C, Some(crate::graph::item_arena::alloc_current($X)))' \
  crates/ffdec-lib/src/flash/action/model

# visitor.visit expects &dyn; value() now returns ItemRc:
ast-grep run -l rust -U \
  -p 'visitor.visit($X.value())' \
  -r 'visitor.visit(&**$X.value())' \
  crates/ffdec-lib/src
```

Rewrites are purely syntactic. The `rewrite-*` rules whose
messages say "only when value() returns ..." are
type-sensitive: check the receiver type (or cargo check
right after) before applying them tree-wide. Re-running a
rewrite can double-apply (e.g. `Some(alloc_current(...))`
still matches `Some($X)`); review the diff.

## Scripting with ast-grep-py (byte-range edits)

For transforms that need custom logic (skip matches by
context, splice several edits per file), drive the same
patterns from Python and splice by byte range:

```bash
uvx --from ast-grep-py python3 - <<'EOF'
from ast_grep_py import SgRoot

src = open("crates/ffdec-lib/src/graph/model/push_item.rs").read()
root = SgRoot(src, lang="rust")
hits = root.root().find_all({"rule": {"pattern": "$X.clone_box()"}})
edits = []
for h in hits:
    recv = h.get_match("X").text()
    rng = h.range()
    edits.append((rng.start.index, rng.end.index, f"clone_id({recv})"))
for start, end, repl in sorted(edits, reverse=True):
    src = src[:start] + repl + src[end:]
print(src[:200])
EOF
```

`range().start.index` / `end.index` are byte offsets into
the source string; apply edits right-to-left so offsets
stay valid.

## Type-sensitive changes: prefer rust-analyzer SSR

ast-grep knows syntax, not types. Renames whose validity
depends on receiver/parameter types (trait signature
flips, `Box<dyn GraphTargetItem>` → `ItemId` conversions,
method renames across impls) belong to rust-analyzer SSR,
which resolves paths against the loaded workspace. CLI
usage (learned rule 3 above): rule args only, no `--`, no
file paths; run from the worktree root:

```bash
rust-analyzer ssr 'fn $N($A) -> Box<dyn GraphTargetItem> ==>> fn $N($A) -> crate::graph::item_arena::ItemId'
```

SSR is slower (needs a workspace load) and still needs a
post-edit `cargo check`; use it when a pattern's receivers
are mixed-type, and ast-grep for purely syntactic bulk
edits (wraps, coercions on already-flipped sites).

## Transforms ast-grep cannot express

Multi-statement restructures (holder/lifetime refactors in
the identity unwraps, binder-flow changes such as
moved-value fixes, control-flow reshaping) cannot be
expressed as a single pattern/replacement pair. For those,
use ast-grep-py byte-range scripting (above) with custom
logic, rust-analyzer SSR, or a single-site edit — never
text-regex patching, which drifts from the AST and
corrupts semantics silently.

## Why ast-grep-py for type flips (evidence)

Type-node flips (`Box<dyn GraphTargetItem>` → `ItemId`)
were tried in tier order. Preference order: (1)
rust-analyzer SSR; (2) ast-grep YAML rule; (3)
ast-grep-py byte-range edits only with the evidence
below recorded here first.

1. rust-analyzer SSR (1.100.0). Early attempts failed
   identically — `can't parse 'rule', Parse error:
   Cannot find delimiter '==>>'` — for the type form,
   the no-spaces form, the `==>` form, and the UFCS
   expression form
   `GraphTargetItem::clone_box($a) ==>> crate::graph::item_arena::clone_id($a)`,
   with and without `--`. Root cause (learned rule 3):
   every non-rule argument (file path, `--`) is parsed
   as another rule. Corrected usage verified on a
   scratch cargo project: from the project root,
   `rust-analyzer ssr 'Box<dyn T> ==>> Vec<i32>'`
   (rule arg only) rewrote all 4 `Box<dyn T>` sites in
   place — fields, parameters AND return types, with no
   path scoping. So SSR works, but its whole-workspace
   scope cannot express a layer-scoped flip (it would
   also flip the trait signatures and unmigrated
   layers). For the AS2 model flip, tier 2 is used.
2. ast-grep YAML rules:
   - Bare type patterns do not parse: patterns are
     parsed as expressions (`Box<dyn GraphTargetItem>`
     is an ERROR node), and
     `ast-grep run -p 'Box<dyn GraphTargetItem>' --selector generic_type`
     fails: `Cannot parse query as a valid pattern ...
     selector 'generic_type' matches no node in the
     context 'Box<dyn GraphTargetItem>'`.
   - `kind: generic_type` + `regex:` scans the right
     sites (`rewrite-box-type`, 302 in
     `flash/action/model`) but `ast-grep run --kind generic_type`
     matches every generic type (36 nodes in one model
     file, 16 of them `Box<dyn GraphTargetItem>`) with
     no text filter, so it cannot apply the flip.
   - Pattern object with context+selector parses and
     scans correctly (302 in the model dir), and
     `ast-grep scan -r <rule> -U <path>` applies `fix:`
     (16 changes on a scratch model file copy). Adding
     a composite `not: {inside: ...}` gate for
     `fn return_type(&self) -> Box<dyn GraphTargetItem>`
     / `fn clone_box(&self) -> Box<dyn GraphTargetItem>`
     ancestors excludes the trait returns it must not
     flip (scratch file: 14 of 16 sites, both returns
     untouched; an earlier variant without the return
     type in the inside-pattern matched 16/16 — the
     pattern must name the return type). This is the
     rule applied for the AS2 model flip:
     `rules/rewrite-box-type-context.yml`.
3. ast-grep-py byte-range edits over `generic_type`
   nodes selected by kind + exact text. Used for an
   earlier AS2 model flip attempt (302 sites, applied
   before the tier order was settled); that batch was
   reverted with `git checkout` and redone via tier 2.
   Tier 3 remains the fallback for transforms no rule
   above can express (multi-statement restructures —
   see "Transforms ast-grep cannot express").

### S-F source flip evidence (2026-12-21)

Tier 2 applied first: `rewrite-rc-source-type-context.yml`
(pattern-object context+selector on `generic_type`)
flipped 420 `Rc<dyn GraphSourceItem>` type nodes.
Remaining sites are expression-level restructures the
type rule cannot express; tiers 1-2 were tried and
failed as follows (all verified on scratch files):

- Tier 1 SSR:
  `rust-analyzer ssr 'Rc::new($e) as crate::graph::item_arena::SourceId ==>> crate::graph::unit_arena::alloc_source_box_current(Box::new($e))'`
  completed with only cyclic-dep warnings and changed
  nothing (52 `as Rc<dyn GraphSourceItem>` cast sites
  remained). The cast type in source is
  `Rc<dyn GraphSourceItem>`, not the flipped spelling,
  and the corrected-spelling rule matches no nodes.
- Tier 2 YAML patterns on cast expressions: plain
  pattern `Rc::new($e) as Rc<dyn GraphSourceItem>`,
  pattern-object context+selector
  (`type_cast_expression`), pattern+`regex:` filter,
  and closure patterns
  (`$f.map(|$v| $v as crate::graph::item_arena::SourceId)`)
  all scan zero matches (scratch-verified); only
  exact-text patterns match literal instances.
  `kind: type_cast_expression` + `regex:` finds the
  cast sites but a regex rule's `fix:` cannot capture
  and re-wrap the inner expression, so it cannot apply
  the restructure.
- Tier 3 (ast-grep-py byte-range edits, used for the
  value-level rounds only): cast-expression
  restructures (`Rc::new($e) as Rc<dyn GraphSourceItem>`
  -> `alloc_source_box_current(Box::new($e))`),
  map-cast garbles (`|ins| ins as SourceId` ->
  `alloc_source_current(ins)`), and rustc
  expected/found wraps (`Option<Rc<..>>` ->
  `Option<SourceId>` via `.map(alloc_source_current)`
  closure, `Rc<..>` -> `alloc_source_current(..)`).
  Macro token-tree signatures (comparison/arithmetic/
  bitwise/logical macros) are single-site edits (tier 2
  rules do not parse inside `macro_rules` bodies).
  Method-chain patterns with metavariable arguments
  (`must_source_rc($e).as_any()`) also scan zero matches
  (scratch- and file-verified), while exact-text patterns
  match only literal instances; the
  `as_any` -> `source_as_any` rename on `SourceRc`
  receivers (tracked from `must_source_rc(..)` bindings)
  is therefore also tier 3.
- S-G: error-driven wraps garble return-type spans
  (`alloc_current(ItemRc)` as a type). The tier-2
  context+selector revert rule fails to parse
  (`selector 'generic_type' matches no node` in the
  garbled context), so the revert is tier-3 AST
  byte-range edits on function-item return-type
  children only.
- S-G convert-arg unwraps
  (`convert_expr($a, &**must_rc($b))`): tier 1 SSR fails
  three ways from the worktree root - `Failed to resolve
  path convert_expr`, `crate::ir::convert::convert_expr`,
  and `ffdec_lib::ir::convert::convert_expr` (exact
  errors); tier 2 pattern `&**must_rc($e)` parses with
  an ERROR node and matches nothing. The unwrap is
  therefore tier-3 ast-grep-py (error-driven byte
  ranges), as are the remaining expected/found value
  wraps.
- unbounded_boxed unwrap (`alloc_current(<expr ending in
  unbounded_boxed()>)` -> bare call, 166 sites):
  tier-2 metavariable patterns match 0 (probed: bare
  type/metavariable patterns parse to ERROR nodes);
  tier-3 ast-grep-py `sg_unbounded.py` walks
  `call_expression` nodes (alloc_current last-segment,
  single non-punctuation argument ending in
  `unbounded_boxed()`), char-index edits descending.
  20 macro token-tree sites (invisible to node walks)
  used exact-text replaceAll (tier 2 literal pattern).
  Grammar note: `arguments` children include `(`, `)`,
  `,` punctuation kinds — filter them (first version
  filtered only `,` and matched 0).
- objects_hash_code unwrap (`Some(&**must_rc(X))` ->
  `Some(X)` inside `objects_hash_code(...)`, 55 sites):
  same tier-2-proof pattern class as S-G convert-arg
  unwraps (metavariable `&**must_rc($e)` parses to ERROR
  node, 0 matches); tier-3 `sg_hashcode.py` walks
  `call_expression` nodes and descends
  reference/unary deref chains to the `must_rc` call.
  Grammar note: `&**x` parses as
  reference_expression(&) -> unary(*) -> unary(*) ->
  call (three levels, not two).

## absolute_paths / unused_qualifications shortening (tier 3 evidence)

The workspace-wide `clippy::absolute_paths` (max 3 segments)
and `unused_qualifications` fix (11,359 + 1,165 unique sites,
1,382 files) is tier 3: ast-grep-py byte-range splicing of
clippy JSON diagnostic spans, with module scopes, existing
`use` bindings, and local items parsed from the tree-sitter
AST (`SgRoot`, kinds `mod_item`/`use_declaration`/item kinds).
Tiers 1-2 cannot express it:

- Tier 1 (SSR): a rule rewrites one resolved path to one
  literal replacement workspace-wide, but the correct
  replacement is per-scope: import the item (or its enum
  for `Enum::Variant` spans) in the innermost module and
  shorten only there, aliasing on per-scope name
  collisions. SSR also cannot insert the per-file `use`
  lines (grouped by scope) that the shortening requires.
- Tier 2 (`ast-grep run` pattern/replacement): the span to
  replace is only the path prefix up to the last segment
  (generics and `::Variant`/associated suffixes stay), and
  which segment is the importable item is semantic
  (penultimate UpperCamel segment for variants/associated
  items, final segment otherwise; turbofish `::<T>` and
  generic-nested paths need span parsing, not a syntactic
  pattern). `clippy::absolute_paths` emits no machine
  suggestion (0/11,359), so there is no pattern instance to
  key on; `unused_qualifications` suggestions (1,165/1,165)
  were applied from the same JSON spans (the mechanism
  `cargo clippy --fix` uses), judged against suggestion
  ranges rather than diag spans so sites nested inside a
  generic argument of an unused-qualified path still get
  their own fix. Overlap of the two lints was resolved by
  applying the unused suggestion and skipping the absolute
  replacement for that prefix.
- Collision handling is per-scope custom logic: bare name
  when free, `use ... as ParentName`-style alias on
  clash with an existing binding, local item, prelude
  name, or a second same-named import; prelude-canonical
  `std::`/`core::` paths (`HashMap`, `Vec`, ...) shorten
  with no new import. Remaining clashes found by the
  compiler (function-local shadow bindings such as a
  local `const TAU`/`let part_key`) were fixed per site
  (drop the shadow const, or a short module import such
  as `graph_part::part_key`).

## Graph -> GraphContext rename (tier 2 evidence)

Renaming the `Graph` type to the plain-data
`GraphContext` (step 1 of dissolving its impl blocks
into free functions):

- Tier 1 SSR from the worktree root fails both forms:
  `rust-analyzer ssr 'crate::graph::graph::Graph ==>> crate::graph::graph::GraphContext'`
  and `'crate::graph::graph::Graph ==>> GraphContext'`
  both end in `Parse error: Failed to resolve path`
  (the virtual workspace root has no `crate::graph`
  context to resolve against).
- Tier 2 YAML kind rules applied instead:
  `rules/rename-graph-type.yml` (`kind: type_identifier`,
  `regex: ^Graph$`, covers impl headers and type
  positions; 190 sites) and
  `rules/rename-graph-ident.yml` (`kind: identifier`,
  `regex: ^Graph$`, covers `use` paths and `Graph::`
  associated calls; 139 sites), applied with
  `ast-grep scan -r <rule> --update-all` over
  `crates/ffdec-lib/src`, `crates/ffdec-lib/tests` and
  `bin/decompiler/src`. `cargo check -p ffdec-lib
  --all-targets` clean afterwards; the syn graph scan
  (authoritative) confirms zero `Graph` path segments
  remain in `src`.

## Dissolve `impl GraphContext` into free functions (tier 3 evidence)

Scripts: `scripts/ast-grep/dissolve_graph.py` (the impl
blocks in `graph/graph/*.rs` become free functions
taking `graph: &GraphContext` / `&mut GraphContext` as
the first parameter, `self` rewired to `graph`, callers
rewired `recv.method(a)` -> `method(recv, a)` with
per-file `use` lines computed from the method->module
map). Tier 3 because:

- Tier 2 patterns: removing the `impl` wrapper needs
  per-function receiver insertion (`&self` ->
  `graph: &GraphContext`, `&mut self` ->
  `graph: &mut GraphContext`, receiverless assoc fns
  renamed), `self.method(...)` -> `method(graph, ...)`
  rewrites that must know each callee's defining
  module to emit imports, and dedent of every body —
  no single pattern/replacement pair expresses the
  receiver-kind-dependent insertion, and a YAML rule
  cannot compute the call graph for the `use` lines.
- Tier 1 SSR: method-call rewrites by receiver name are
  not type-checked patterns (`$g.translate($a)` matches
  every `translate` receiver), and the same workspace
  -root path-resolution failure as the rename above
  blocks path-qualified rules.
- The script therefore walks tree-sitter ASTs
  (`SgRoot`, `impl_item`/`function_item` kinds),
  splices byte-range edits back-to-front, and the
  compiler verifies the result (`cargo check` +
  scoped nextest + the syn graph scan at
  `EXPECTED_MAX = 0`).

## Stripping one lint from combined lint attributes (tier 3 evidence)

Script: `scripts/ast-grep/strip_expect_used.py`
(removes the `clippy::expect_used` token from combined
`#[expect(...)]` attributes, deletes sole-lint ones
including inner `#![expect(...)]`).

- Tier 2 patterns: sole-lint deletion works
  (`#[expect(clippy::expect_used, reason = $R)]`, 81
  sites), but multi-node patterns do not span the
  attribute token list: `#[expect($$$A, clippy::expect_used, reason = $R)]`
  matches 0 of the 23 remaining combined attributes,
  and the looser `$$$A ... $$$B` form matches 2.
  Explicit-lint patterns match only their exact shape
  (e.g. `too_many_lines, expect_used` = 6 sites).
- The script therefore selects `attribute_item` nodes
  by kind + exact token text, splits the attribute
  body on top-level commas (string-aware, since
  reasons contain commas), drops the `expect_used`
  segment, and splices byte ranges back-to-front.

`scripts/ast-grep/generalize_hashers.py` generalizes
`HashMap`/`HashSet` parameters of the functions
carrying `clippy::implicit_hasher` expectations over a
fresh `S: BuildHasher` type parameter (signature-node
byte splices; tier 2 cannot add generics + bounds
conditionally on existing generic lists). The
`strip_expect_used.py` script (now token-parametrized)
then removes the satisfied expectation tokens.

`scripts/ast-grep/rewrite_cast_reasons.py` rewrites
parity-worded `cast_*`/`float_cmp` reasons to
invariant statements (bounds/exactness clauses kept,
Java framing dropped) via a reviewed exact/rule table
in the script; it asserts no parity word survives.
The cast/float attributes themselves stay as the
justified-keep floor (intentional casts), tracked in
`tests/lint_justified_keep.txt`.

`scripts/ast-grep/rewrite_structural_reasons.py`
rewrites parity-worded `too_many_arguments` /
`too_many_lines` / `cognitive_complexity` /
`struct_excessive_bools` reasons the same way: only
the reason literal is spliced, chosen by lint family
(threaded-value forwarding, dispatch-contract arity,
sequential phases over shared state, independently
accessed flags); it asserts no parity word survives.
The attributes themselves stay until their sites are
refactored or split; the per-lint ceilings in
`tests/lint_allowlist.txt` ratchet down only. Inner
`#![...]` attributes are not reached by the walker;
the five remaining sites were single-site edits.
The `ClipEventFlags` bool-field conversion used a
tier-3 field-access surgeon: reads `.clip_event_x`
become `.clip_event_x()` and writes become
`.set_clip_event_x(v)` across `src`/`tests`
(struct-literal sites fixed by hand); the struct
itself was replaced node-wise (flags `u32` plus
generated accessors) after the 19 fields were
enumerated in struct order. Scripts live with the
lane scratch (`gen_clip_flags.py`,
`clip_flags_surgeon.py`); behavior is pinned by
`clip_actions_test` and the place-object tests.

Deleting sole-lint attributes between a doc comment
and its item left blank lines behind
(`clippy::empty_line_after_doc_comments`, 55 sites).
That lint emits no spans or machine-applicable
suggestions (verified in `--message-format=json`:
children carry 0 spans), so `cargo clippy --fix`
cannot apply it and ast-grep patterns cannot see
blank lines. `scripts/ast-grep/fix_doc_blank_lines.py`
walks sibling pairs (doc `comment` node followed by
an item node with a blank line in the gap) and
splices the gap's blank line out by byte range.
