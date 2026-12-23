# ast-grep recipes

Verified mechanical-rewrite recipes for bulk Rust edits, so lanes
never fall back to regex or byte-span patching. Each recipe is a
`rule.yml` plus a `before.rs`/`after.rs` fixture pair, proven
against ast-grep 0.51.4 (`ast-grep --version`) by running the rule
on a scratch copy of `before.rs` until a pass applies 0 changes
and diffing against `after.rs`. The fixtures are syntax-only
(never compiled); the proof commands run from the repo root, and
the 8-pass bound exceeds every fixture's nesting depth — if a
real target still matches after the bound, the `fix` re-matches
its own output and the rule needs a `not` guard (see Pitfalls).
Recipes are standalone (`-r <file>`); they are not part of the
`sgconfig.yml` ruleDirs used by the arena-migration lint scan.

## 1. `chained-downcast/` — chained method-call rewrite

NOTES: The pattern names the whole chain, so whitespace and line
breaks inside it are irrelevant, and a metabariable splices into
the new method name (`$A.as_$T()` yields `item.as_Foo()`); nested
chains (the receiver is itself a match) resolve one nesting level
per pass — a listing shows both matches, an update pass applies
the outer and skips the overlapping inner without corrupting
text, the next pass applies the inner — hence the fixpoint loop,
never a single assumed pass. Comment safety is load-bearing: a
`fix` replaces the whole matched node and re-emits only captured
metavariables, so no matcher shape (plain `pattern`, or `kind` +
`has` selecting the same `call_expression`) can preserve tokens
inside the span — an in-chain comment would be silently dropped.
The rewrite therefore carries a `not: has` guard over
`line_comment`/`block_comment` nodes (with `stopBy: end`; the
default descendant walk misses the comment — verified) that
excludes commented chains entirely: the fixture's
trailing-comment chain survives verbatim in `after.rs`, while
its leading comment outside the span is preserved around the
rewrite. `check.yml` is the companion pre-check — severity
`error`, deliberately no `fix` — reporting exactly the excluded
chains (and exiting nonzero) as the hand-edit queue: move such
comments out of the chain or rewrite those sites manually, then
re-run it until clean. Mandatory protocol before any tree-wide
`--update-all`: dry-run `ast-grep scan -r <rule> <path>` without
`--update-all` and review the match count, run `check.yml`,
hand-edit what it reports, only then apply (see Pitfalls).

```bash
cp scripts/ast-grep/recipes/chained-downcast/before.rs /tmp/opencode/chained-downcast.rs
ast-grep scan -r scripts/ast-grep/recipes/chained-downcast/check.yml /tmp/opencode/chained-downcast.rs
# expect: exactly 1 error (the commented chain), exit 1 — the hand-edit queue
for i in 1 2 3 4 5 6 7 8; do ast-grep scan -r scripts/ast-grep/recipes/chained-downcast/rule.yml --update-all /tmp/opencode/chained-downcast.rs; done
ast-grep scan -r scripts/ast-grep/recipes/chained-downcast/rule.yml /tmp/opencode/chained-downcast.rs
diff -u scripts/ast-grep/recipes/chained-downcast/after.rs /tmp/opencode/chained-downcast.rs
```

## 2. `trait-to-free-function/` — trait method call to free-function dispatch

NOTES: Two arity rules (zero-argument first, then with-arguments)
rewrite `$X.draw()` / `$X.draw($ARG, $$$REST)` to
`dispatch::draw(&$X)` / `dispatch::draw(&$X, $ARG, $$$REST)` —
split by arity so the zero-argument call never acquires a stray
`, ` from an empty `$$$ARGS` (the single-rule form emitted
`dispatch::draw(&helper, )`), and made disjoint by `not: pattern`
guards that reserve parenthesized-reference receivers for their
own two rules, so all four rules apply correctly in one snapshot
pass (fixture: 5 changes, second pass 0; run order within the
file is therefore not load-bearing, but zero-argument is listed
first). Reference choice: plain rules add `&` (`&$X`) because a
place receiver needs it, so a receiver binding that is already
`&Item` (fixture `item_ref`) rewrites to `&&Item`, which
deref-coerces to `&Item` for an `&Item` parameter and is the safe
default; switch the fix to bare `$X` only when the receiver
expression already yields exactly the reference the dispatch
signature takes and no coercion applies, as a separate scoped
scan — in one pass a bare-`$X` twin would ambiguously overlap
the `&$X` rule. A syntactically visible reference receiver
`(&expr).draw(...)` has its own zero/with-args rules binding the
inner expression and adding exactly one `&` (`(&raw_item())` →
`&raw_item()`, never `&(&raw_item())`). The rules remain
syntactic (any receiver type with a `draw` method;
`canvas.reset()` untouched only because the name differs) —
scope by path, count first, `cargo check` after; for mixed
receiver types use SSR (recipe 6), and enum-`match` dispatch
arms are per-type knowledge to write at the dispatch definition,
not a generic rewrite.

```bash
cp scripts/ast-grep/recipes/trait-to-free-function/before.rs /tmp/opencode/trait-to-free-function.rs
for i in 1 2 3 4 5 6 7 8; do ast-grep scan -r scripts/ast-grep/recipes/trait-to-free-function/rule.yml --update-all /tmp/opencode/trait-to-free-function.rs; done
ast-grep scan -r scripts/ast-grep/recipes/trait-to-free-function/rule.yml /tmp/opencode/trait-to-free-function.rs
diff -u scripts/ast-grep/recipes/trait-to-free-function/after.rs /tmp/opencode/trait-to-free-function.rs
```

## 3. `dyn-type-to-enum/` — type rename across generics, paths, use-trees

NOTES: Bare types do not parse as patterns, so the type rules use
pattern-object context+selector (`generic_type` for
`Box<dyn Draw>`, `reference_type` for `&dyn Draw`); the inner-node
rule also covers `Vec<Box<dyn Draw>>` because it matches the
inner `Box<...>` node wherever it sits. All three rules in the
file apply together in one snapshot pass (6 changes on the
fixture). The `&dyn` fix must stay quoted — unquoted
`fix: &DrawKind` is a YAML anchor and the rule matches but
applies no fix (its JSON has no `replacement` field). The
use-tree rule is gated `inside: use_declaration` with
`stopBy: end` (without it the default ancestor walk stops inside
the nested `use_tree` nodes and matches 0 — verified); trait
definitions and `impl` headers are not renamed by these rules,
so renaming the trait item itself belongs to a resolved rename
(SSR or LSP rename-symbol), with the compiler enumerating any
remaining sites.

```bash
cp scripts/ast-grep/recipes/dyn-type-to-enum/before.rs /tmp/opencode/dyn-type-to-enum.rs
for i in 1 2 3 4 5 6 7 8; do ast-grep scan -r scripts/ast-grep/recipes/dyn-type-to-enum/rule.yml --update-all /tmp/opencode/dyn-type-to-enum.rs; done
ast-grep scan -r scripts/ast-grep/recipes/dyn-type-to-enum/rule.yml /tmp/opencode/dyn-type-to-enum.rs
diff -u scripts/ast-grep/recipes/dyn-type-to-enum/after.rs /tmp/opencode/dyn-type-to-enum.rs
```

## 4. `add-use-once/` — add a missing `use` once per file

NOTES: Insertion anchors on an existing line (`use
std::rc::Rc;`, matched by `kind` + anchored `regex`) and the
`not: inside source_file has …` guard makes the rule idempotent
once per file — verified: pass 2 applies 0 changes (the `|-`
YAML block keeps the inserted lines from leaving a doubled
blank line). The limitation is the anchor: files without that
exact line (or with it formatted differently) match 0, and a
generic "insert a use into any file" rule cannot know where
imports belong. The correct split is ast-grep for the call-site
rewrites that need the import, then imports per file with the
edit tool, driven by the compiler's unresolved-name errors from
`cargo check`, which enumerate exactly the files and lines
needing a `use`; do not invent a second per-file insertion
mechanism.

```bash
cp scripts/ast-grep/recipes/add-use-once/before.rs /tmp/opencode/add-use-once.rs
for i in 1 2 3 4 5 6 7 8; do ast-grep scan -r scripts/ast-grep/recipes/add-use-once/rule.yml --update-all /tmp/opencode/add-use-once.rs; done
ast-grep scan -r scripts/ast-grep/recipes/add-use-once/rule.yml /tmp/opencode/add-use-once.rs
diff -u scripts/ast-grep/recipes/add-use-once/after.rs /tmp/opencode/add-use-once.rs
```

## 5. `add-parameter/` — signature change: add a parameter and fix call sites

NOTES: Two rules (definition, calls) each carry a `not: pattern`
guard matching their own output, which is what makes the
fixpoint loop converge — unguarded, the call rule re-matches
`render(ctx, …)` and prepends `ctx` again every pass (observed:
`render(ctx, ctx, …)`). Patterns must spell everything around
the insertion point: the definition pattern names `pub` and
captures the return type as `$RET`, because a pattern without
them matches 0 (verified); re-emitted `$$$BODY` collapses to one
line, so run `cargo fmt` after. Inserting at a later position
uses the same mechanism with the leading parameters/arguments
captured as named metavars and re-emitted before the new one.
The resolved alternative is rust-analyzer SSR from the workspace
root, e.g. `'crate::render::render($a, $b) ==>> crate::render::render(ctx, $a, $b)'`
(here `ctx` must resolve at each site): SSR matches by resolved
path, so same-named functions in other modules are untouched,
but its arity is fixed by the pattern (one rule per arity) and
it loads the whole workspace; prefer ast-grep `$$$` rules for
variadic bulk, SSR when name collisions make syntax unsafe
(SSR form is guidance, not fixture-proven — it needs a loaded
workspace).

```bash
cp scripts/ast-grep/recipes/add-parameter/before.rs /tmp/opencode/add-parameter.rs
for i in 1 2 3 4 5 6 7 8; do ast-grep scan -r scripts/ast-grep/recipes/add-parameter/rule.yml --update-all /tmp/opencode/add-parameter.rs; done
ast-grep scan -r scripts/ast-grep/recipes/add-parameter/rule.yml /tmp/opencode/add-parameter.rs
diff -u scripts/ast-grep/recipes/add-parameter/after.rs /tmp/opencode/add-parameter.rs
```

## 6. `struct-field-rename/` — struct field rename; method rename

NOTES: The definition and literal rules are scoped to `Config`
by spelling the type, and `$$$REST` carries the remaining
fields (re-emitted on one line; `cargo fmt` restores layout).
They deliberately do not touch field accesses (`cfg.name` is
unchanged in the fixture), shorthand literals, or destructuring
patterns — flipping only the definition breaks those sites, so
either add scoped pattern rules per shape or let compiler
errors enumerate the residue and fix per site; a blanket
`kind: field_identifier` rename would also hit other structs'
same-named fields. The method-rename rule is syntactic (any
receiver with `old_title`); when receiver types are mixed, use
rust-analyzer SSR in UFCS form from the workspace root, e.g.
`'crate::config::Config::old_title($r) ==>> crate::config::Config::new_title($r)'`,
which resolves to the one impl (guidance, not fixture-proven;
the definition's own rename is an LSP rename-symbol or edit).

```bash
cp scripts/ast-grep/recipes/struct-field-rename/before.rs /tmp/opencode/struct-field-rename.rs
for i in 1 2 3 4 5 6 7 8; do ast-grep scan -r scripts/ast-grep/recipes/struct-field-rename/rule.yml --update-all /tmp/opencode/struct-field-rename.rs; done
ast-grep scan -r scripts/ast-grep/recipes/struct-field-rename/rule.yml /tmp/opencode/struct-field-rename.rs
diff -u scripts/ast-grep/recipes/struct-field-rename/after.rs /tmp/opencode/struct-field-rename.rs
```

## 7. `macro-sites/` — patterns inside macro invocations and `macro_rules!` bodies

NOTES: Expression patterns match 0 inside macro invocation
token trees and `macro_rules!` bodies — verified on the fixture,
where only the plain-context site rewrites, the invocation and
definition sites stay untouched, the diff is empty at fixpoint,
and a final scan reports 0 matches that do not mean "no sites
left". What ast-grep can see is the invocation as a whole:
`kind: macro_invocation` finds invocations, and a
whole-invocation pattern like `measure!($$$ARGS)` matches with
`$$$ARGS` bound to raw tokens (`item`, `.`, `measure`, `()`),
usable only for whole-invocation rewrites, never for
sub-expression structure. Fallback for token-tree sites is the
edit tool per site; locate leftovers with compiler errors after
the plain-context flip, not with ast-grep counts.

```bash
cp scripts/ast-grep/recipes/macro-sites/before.rs /tmp/opencode/macro-sites.rs
for i in 1 2 3 4 5 6 7 8; do ast-grep scan -r scripts/ast-grep/recipes/macro-sites/rule.yml --update-all /tmp/opencode/macro-sites.rs; done
ast-grep scan -r scripts/ast-grep/recipes/macro-sites/rule.yml /tmp/opencode/macro-sites.rs
diff -u scripts/ast-grep/recipes/macro-sites/after.rs /tmp/opencode/macro-sites.rs
```

## Pitfalls (all observed while proving these recipes)

- Fixpoint, with a bound: run `ast-grep scan -r <rule>
  --update-all <path>` repeatedly until a pass applies 0 changes
  (a match listing with `--update-all` prints `Applied N
  changes`; no output means 0). Overlapping matches are safe —
  an update pass applies a non-overlapping subset (a nested
  match's outer node wins) and skips the rest, unlike byte-span
  splicing — but that also means one pass is rarely enough for
  nested chains. Cap the loop (the recipes use 8 passes); still
  matching at the cap means the `fix` re-matches its own output.
- Own-output rematch: any rewrite whose output still matches
  its pattern (`render($$$ARGS)` -> `render(ctx, $$$ARGS)`)
  diverges pass over pass. Guard with `not: pattern` naming the
  output shape, or `not: {inside/has: …}`; verify idempotence
  by running the same scan twice and requiring the second pass
  to apply 0.
- Mandatory dry-run before any `--update-all`: never apply
  tree-wide on first contact. Run `ast-grep scan -r <rule>
  <path>` without `--update-all` (diagnostics only), review the
  match count, run any recipe pre-check (recipe 1's `check.yml`
  is the model: severity `error`, no `fix`, hand-edit queue),
  and only then apply; afterwards re-scan to 0 matches (and
  pre-check clean) before `cargo fmt` + compiler check.
  `--json=compact` shows each match's `text`, `range`,
  `replacement` and `metaVariables` — count matches before
  applying, and check `replacement` exists (a match with no
  replacement means the `fix` was misparsed, e.g. the YAML
  anchor trap in recipe 3). `ast-grep run -p '<pattern>' -r
  '<rewrite>' -l rust <path>` previews one-off pairs the same
  way; add `-U` only to apply.
- Review the diff after every rule: `git diff` on the targets.
  Re-emitted `$$$` sequences (bodies, parameter/field lists)
  collapse onto one line and comments inside a matched span are
  dropped by the whole-node replacement (comments outside
  survive — recipe 1's guard + `check.yml` exists precisely
  because of this; give any rule whose spans may contain
  comments an equivalent guard/pre-check); run `cargo fmt` after a
  bulk rewrite, then `cargo check`/clippy and let compiler
  errors enumerate what syntax alone could not reach (imports,
  macro sites, field accesses).
- Rule ordering: multiple documents (`---`) in one rule file
  apply together in a single snapshot pass — there is no
  ordering between them, and overlapping matches across rules
  lose all but one application. Order-dependent transforms are
  separate scans in sequence, with the intermediate diff
  reviewed between them.
- Relational rules default to a short ancestor/descendant
  walk: `inside`/`has`/`follows` over distant ancestors need
  `stopBy: end`, otherwise they silently match 0 (verified for
  `inside: use_declaration`). Patterns are likewise exact about
  modifiers and return types (`pub`, `-> $RET`) and bare types
  need pattern-object context+selector; a 0-match scan usually
  means the pattern spells the source wrong, not that the sites
  are absent — check with `--json=compact` on a known site.
- YAML traps encountered: quote fixes starting with `&`
  (`fix: '&DrawKind'`), and use `|-` (strip) rather than `|` for
  inserted multi-line fixes so replacement text has no trailing
  blank line beyond what follows the matched node.
- One-offs without a file: `ast-grep scan --inline-rules
  '<yaml, multiple rules separated by --- >' <path>` (add
  `--update-all` to apply). Promote any pair used twice into a
  `rule.yml` under `scripts/ast-grep/rules/` or here, with a
  fixture proof.
- Counts are not completeness: a 0-match scan proves only that
  this rule sees nothing left. Macro token trees (recipe 7),
  unresolved imports (recipe 4) and same-shape-different-type
  sites (recipe 6) are invisible to counts by construction;
  the compiler is the completeness oracle after every bulk
  rewrite.
