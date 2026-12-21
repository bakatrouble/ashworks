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
which resolves paths against the loaded workspace:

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
