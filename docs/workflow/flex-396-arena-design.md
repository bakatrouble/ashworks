# FLEX-396 design: arena-allocated item graph

Status: survey + design only. No source changes landed with this
document. Implementation starts after the FLEX-391/FLEX-395 clone
sweep branch merges to master (this branch is the pre-arena state
the migration diffs against).

Bar (from FLEX-396): observable output equality only — AS2 corpus
gate + AVM2 samples + FLEX-390 sweep outcome counts unchanged (no
new body-errors/timeouts, no ok→error transitions); memory/time on
offender rows (60, 190, 345, 521, 14815) must improve or hold.
Java clone/share semantics are not required.

## 1. Survey (ffdec-lib/src, pre-arena master state)

| Pattern | Count |
|---|---|
| `impl GraphTargetItem for …` | 222 |
| `fn clone_box` definitions (trait default + overrides) | 268 |
| `.clone_box()` call sites | 653 |
| `Box<dyn GraphTargetItem>` lines | 1,769 |
| `Vec<Box<dyn …Item>>` lines | 448 |
| `Rc<dyn GraphSourceItem>` lines | 523 |
| `.clone()` calls (all types) | 3,667 |
| `#[derive(Clone)]` lines | 686 |
| manual `impl Clone for` | 135 |

Key structures:

- `GraphTargetItem` trait —
  `crates/ffdec-lib/src/graph/graph_target_item/mod.rs:28`
  (`: SimpleValue + Debug`; `clone_box` default deep-copies via
  `Self: Clone` where required; shared-carrier hooks
  `is_shared_carrier`/`shared_inner_rc` already exist for the
  Rc-shared items landed by the clone sweep).
- `GraphSourceItem` — `graph/graph_source_item.rs:17`;
  `GraphSourceItemContainer` — `graph/graph_source_item_container/mod.rs:51`.
- `TranslateStack` — `graph/translate_stack/mod.rs:50`:
  `items: Vec<Box<dyn GraphTargetItem>>` dual-carried index-aligned
  with `ir_items: Vec<Option<ExprRef>>`, plus `ConversionMemo`
  (computed-value DAG sharing), cached `Box<PopItem>`, output queues.
- Storage cells: `SharedActions = Rc<RefCell<Vec<Box<dyn Action>>>>`
  and `SharedActionItems = Rc<RefCell<HashMap<String,
  Box<dyn GraphTargetItem>>>>`
  (`flash/action/action_graph_source/mod.rs:41,46`);
  `GraphPartRef = Rc<RefCell<GraphPart>>` (`graph/graph_part/mod.rs:24`).
- Print work budget — `graph/graph_target_item/target_base.rs`:
  thread-local `CLONED_ITEMS`/`PATH_STEPS` counters incremented in
  `TargetBase::clone` (`impl Clone for TargetBase`, ~:211);
  `PRINT_CLONE_BUDGET = 2_000_000` (:110) tripped inside the clone
  itself via `check_print_budget()` (:196, panic message
  `printGraph work budget exceeded.`); path budget
  min 12M / 16,384 per part / max 256M (:132-134);
  `BudgetSessionGuard` scopes counters per nested print (:153).
- Second-pass coordination: `ActionSecondPassContext`
  (thread-local current, `open`/`close`/`current`) and
  `GraphKey { first/start/last_action_address, size, start_ip,
  path }` (`flash/action/action_second_pass.rs:75,119`);
  `open()` has exactly one call site (`actions_to_tree`,
  `flash/action/cleaners/clean_actions.rs:147`), now panic-safe via
  the clone sweep's `SecondPassGuard` drop (commit `2ee37a888`).
- Legacy `process_ifs` takes `&mut Vec<Box<dyn GraphTargetItem>>`
  (`graph/graph/process_ifs.rs:46`); the IR twin operates on
  `Vec<Stmt>` (`ir/process_ifs.rs:46`).
- Arena precedents already in tree: `ExprRef = Rc<Expr>`
  immutable DAG (`ir/mod.rs:120`), print-phase
  `StmtList = Rc<RefCell<GraphPartMarkedArrayList<Stmt>>>`
  (`ir/print_arena.rs:24`), `ConversionMemo` DAG sharing.
- Clone-sweep interim measures the arena will delete as redundant:
  Rc-shared `inner_functions`, constant pools and Push values;
  segment-range slicing instead of prefix clones; cleaner
  double-copy removal. These stay until their layer lands.

Root cause recap (FLEX-395 ledger): deep `clone_box`/`Clone`
recursion expands shared subtrees (DAG→tree), so cost/memory grow
exponentially with nesting (row 60: 59.3 GB pre-fix, 95 MB after
the Rc-share stopgap). The arena removes the representational
cause instead of budgeting the symptom.

## 2. Target architecture

One arena per decompile unit. A *unit* is one top-level
`actions_to_tree` translation (a script/function body including
nested functions translated inside it), mirroring the existing
second-pass context lifetime: created where
`ActionSecondPassContext::open()` happens today when no context is
current, dropped when the unit ends (drop-guard semantics already
proven in `clean_actions.rs`).

```text
ItemArena {
    items: Vec<Box<dyn GraphTargetItem>>,   // transitional store, layer 1
    // final layer: items hold ItemId in child fields; the store is
    // the only Box<dyn> left and Clone/clone_box are deleted.
    nodes_created: u64,        // monotonic, deterministic
    copy_subtree_calls: u64,   // explicit-copy counter (budget input)
    copied_nodes: u64,         // nodes materialized by copy_subtree
}
#[derive(Copy, Clone)] pub struct ItemId(u32);       // cheap handle, allowed Clone
pub struct SourceArena { … }                           // GraphSourceItem store, SourceId(u32)
```

Rules of the end state:

- Graph structures, stacks and lists hold `ItemId`/`Vec<ItemId>`,
  never `Box<dyn …>`. Child fields of items hold ids, not boxes.
- The only way to duplicate a subtree is the explicit, greppable
  `arena.copy_subtree(id) -> ItemId` (structural re-insert with
  child ids remapped) or an explicit share (`arena.share(id)` =
  return the same id, i.e. DAG sharing made visible at the call
  site). Both are counted; `copy_subtree` feeds the copy budget.
- Mutation is by id: `arena.get_mut(id)` with short borrows.
  Methods that need both an item and the arena (printers/lowering
  during transition) take `(&ItemArena, ItemId)` free functions or
  `&mut dyn` accessors per layer; no `RefCell` around the whole
  store in the final design (borrow conflicts are resolved by
  splitting get/get_mut scopes, as `GraphPartRef` usages already do
  with `Rc<RefCell<GraphPart>>`).
- Item types do not implement `Clone`; `GraphTargetItem` has no
  `clone_box` and no object-safe clone shim. `ItemId: Copy` is the
  only sanctioned cheap handle clone.
- `GraphKey` for second-pass data keeps its current fields
  (action addresses survive the migration unchanged); arena ids
  are never persisted across units.

Transitional shape (layers 1–3): the store holds
`Box<dyn GraphTargetItem>` once per item while containers switch
to ids; a transitional trait method `deep_copy_into(&mut Arena)`
replaces `clone_box` so `copy_subtree` can be implemented before
every item's child fields are id-based. The transitional method
must be deleted in the final layer — its presence is tracked by
the source scan (§3b) like `clone_box`.

## 3. Migration-complete test (refined)

Complete only when (a)–(e) pass with an empty allowlist.
Each part is an always-on test/gate, not a manual checklist.

### (a) Structural, type-level

- Remove `Clone` from every `GraphTargetItem` implementor
  (222 impls): delete `#[derive(Clone)]` where the type is an
  item, delete manual `impl Clone for`, remove `clone_box` from
  the trait and all 268 definitions.
- Static assertions in `crates/ffdec-lib/tests/unit/arena_static_test.rs`:
  `assert_not_impl_any!(T: Clone)` (static_assertions) enumerated
  over every concrete item type — the enumeration is generated
  from the `impl GraphTargetItem for X` list so new item types
  fail the build until added (compile error via exhaustive
  const block referencing each type).
- `assert_not_impl_any!(dyn GraphTargetItem: Clone)` plus a
  trybuild compile-fail case: calling `.clone()`/`clone_box()` on
  `Box<dyn GraphTargetItem>` and on a concrete item must not
  compile. Workspace compilation with `-D warnings` is the
  backstop: any surviving `.clone()` on an item value is a
  compile error once `Clone` is gone.
- The only bridge across the boundary is the named operation:
  `ItemArena::copy_subtree` / `share`. Grep-able, counted,
  budgetable. `ItemId`/`SourceId` are `Copy` by design (handles,
  not payloads).

### (b) Structural, source scan (syn, always-on)

New test `crates/ffdec-lib/tests/unit/arena_scan_test.rs` walks
`crates/ffdec-lib/src/**/*.rs`, parses with `syn`
(`syn::parse_file` + `visit::Visit`), and fails with a
`file:line` list on:

1. `Box<dyn GraphTargetItem>` / `Rc<dyn GraphTargetItem>` type
   occurrences outside the arena store module itself;
2. `Rc<dyn GraphSourceItem>` occurrences;
3. `Vec<Box<dyn …Item>>` (any `…Item` trait object in a Vec);
4. `clone_box` identifiers (definition or call) and the
   transitional `deep_copy_into`;
5. `impl Clone for X` / `#[derive(Clone)]` where `X` is collected
   from `impl GraphTargetItem for X` / `impl GraphSourceItem for X`
   in the same walk (syn-only type resolution by name).

Allowlist: `const ALLOWLIST: &[(&str, u32, &str)]` = (file, line,
pattern). It starts at the full pre-arena count, may only shrink,
and each layer commit that shrinks it also lowers a checked-in
`EXPECTED_MAX` count constant; the test fails if the found count
exceeds the allowlist or `EXPECTED_MAX`. Final state:
`ALLOWLIST` empty and `EXPECTED_MAX = 0` — enforced by the test
asserting both constants directly. (syn is already a workspace
dependency via other crates; add as dev-dependency of ffdec-lib
only. Runtime: parse ~700 files, well under a second.)

Plain `.clone()` calls on non-item types are out of scope for
(b) — they are covered by (a) compile failure for item values
and by the FLEX-395 ledger verdicts for the rest.

### (c) Behavioral: output-equality corpus gate

- Baseline binary built from pre-arena master (record full
  commit hash + build command in the gate run header; the binary
  is kept until sign-off).
- AS2 gate: classify harness (`body_source` exact/ws/norm hash
  columns) over `~/tmp/ffdec-corpus-avm1` (21,328 pushed rows),
  3 workers/tree, 25-row chunks, `MemoryMax=8G`, compared with
  `compare_hashes.py`. Pass: `other = 0` unexplained,
  `panic-after-only = 0`, `missing-after = 0`; `ws-only` allowed
  only in the already-known line-break classes. Any `other`
  file gets the fresh-process single-file rerun protocol
  (baseline in-process context-pollution artifacts are a known
  false-positive class — see clone-sweep ledger row 3 — and must
  be re-verified fresh on both binaries before being counted
  either way).
- AVM2 gate: decompile the three sample trees (flex_skins,
  spark-sky-css, 50506aa1) with both binaries; file-set equality
  and `semantic-diff = 0` under whitespace/itemID normalization
  (`compare_trees.py`).
- FLEX-390 sweep parity: outcome counts (ok / body-errors /
  timeout) from a fresh sweep run; pass iff no row transitions
  ok→body-error or ok→timeout (error→ok improvements allowed and
  recorded). The row-14815 timeout-row is classified by the
  sweep itself, identically on both binaries.
- Scoped gates per layer: `cargo nextest run -p ffdec-lib`
  (+ touched crates), clippy `-D warnings` on touched crates,
  `cargo fmt --all --check`, `scripts/check-layout.py`
  (<400 lines/file — new arena module must be split accordingly).

### (d) Resource: offender fixtures + copy budget

- Distilled fixtures committed under
  `crates/ffdec-lib/tests/fixtures/arena/`: prefer synthetic
  action-list builders reproducing each offender's *pattern*
  (row 60: deep nested-function mirroring; rows 190/345/521:
  budget-trip bodies; row 14815: ~106k-action straight-line
  graph) over binary SWF blobs — deterministic, reviewable,
  no corpus dependency. Corpus rows themselves stay in gate (c).
- Each fixture runs as its own nextest test (per-test process →
  RSS attribution is sound): assert wall-time ceiling
  (`Instant`, ≥10× headroom over measured post-arena time to
  avoid CI flake), peak RSS delta via
  `getrusage(RUSAGE_SELF).ru_maxrss` before/after, and exact
  arena counters: `nodes_created`, `copy_subtree_calls`,
  `copied_nodes` (post-migration expectation: `copied_nodes`
  bounded by the fixture's true duplication needs; row-60
  pattern must be 0 — sharing replaces copying).
- Budget: `PRINT_CLONE_BUDGET` (2,000,000, `target_base.rs:110`)
  becomes an arena-copy budget (`ARENA_COPY_BUDGET`, same value)
  enforced inside `copy_subtree` at the crossing, with the same
  typed failure surface (panic message
  `printGraph work budget exceeded.` retained verbatim so CLI
  output/goldens do not change; only the counter source moves
  from `TargetBase::clone` to `copy_subtree`). Path budget
  unchanged. Fixture: a body that tripped the old budget must
  trip the copy budget with the identical error.

### (e) Lifecycle: drop, isolation, determinism

- Live-node accounting: thread-local counters (same pattern as
  `CLONED_ITEMS`) incremented on arena insert, decremented when
  the arena store is dropped/cleared. Test: run one fixture
  unit, drop the arena, assert `live_nodes() == 0` and
  `nodes_created() > 0`; run a second unit and assert its id
  space restarts at the same base (no cross-unit sharing, no
  leaked nodes).
- Determinism: ids are insertion counters only — no HashMap
  iteration order, no pointer/address-derived ids anywhere in
  output paths (audit generated variable/label names during
  migration; any id embedded in output must come from the
  per-unit counter). Tests: same fixture translated twice →
  byte-identical output including generated names; two fixtures
  translated concurrently on two threads (thread-local arenas)
  → outputs identical to sequential runs.
- Panic safety: unit abort (budget trip, compile exception)
  drops the arena via the same guard discipline as
  `SecondPassGuard`; test asserts `live_nodes() == 0` after a
  caught budget panic and that the next unit on the thread
  starts clean.

## 4. Migration layers (workspace green at every commit)

Order per FLEX-396 (graph core → action model → avm2 items →
printers/lowering), refined:

- **L0 — instrumentation:** counters (§3d/e plumbing, inert),
  source scan (§3b) with full allowlist + `EXPECTED_MAX`,
  baseline binary recorded, synthetic fixtures added (asserting
  current-behavior ceilings). No behavior change.
- **L1 — graph core:** `ItemArena` store + `ItemId`;
  `TranslateStack.items`, `process_ifs` list and graph-core
  `Vec<Box<dyn GraphTargetItem>>` containers → `Vec<ItemId>`;
  `clone_box` call sites → `arena.copy_subtree` (transitional
  `deep_copy_into`). Clone-sweep Rc-share stopgaps in graph core
  deleted where ids now express the sharing.
- **L2 — action model:** child fields of AS1/AS2 action items →
  ids (`inner_functions: Vec<ItemId>` replaces the Rc-share;
  `SharedActionItems` values → `ItemId`; `SharedActions` stays
  `Rc<RefCell<Vec<Box<dyn Action>>>>` — `Action` is the source
  side, handled with sources below).
- **L3 — sources + AVM2 model:** `Rc<dyn GraphSourceItem>` sites
  → `SourceArena` ids; AVM2 item child fields → ids; source-side
  `Box<dyn Action>` lists reviewed per FLEX-395 verdicts (only
  arena-backed where cloned on the decompile path).
- **L4 — printers/lowering:** read paths via `arena.get(id)`;
  delete `deep_copy_into`, all item `Clone` impls/derives,
  `clone_box`; scan allowlist → empty; static assertions (§3a)
  enabled. This is the (a)+(b) sign-off layer.
- **L5 — budget + resource sign-off:** copy-budget rename (§3d),
  fixture ceilings tightened to measured values, full gate (c)
  run and posted. FLEX-396 closes only when (a)–(e) pass.

Per-layer proof: scoped nextest + clippy + fmt + layout on
touched crates; offender-row spot checks (rows 60/190/345/521/
14815 single-file, fresh process); AVM2 sample compare at L1,
L3, L4. Full corpus gate (c) at L0 (baseline sanity) and L5
(sign-off), plus on any layer whose diff touches print paths.

## 5. Risks / open questions

- Borrow friction: item methods (printers) needing arena access
  while an item is borrowed. Mitigation: id-based free functions
  and short `get` scopes; if a hotspot proves otherwise, fall
  back to `Rc<RefCell<…>>` *inside* the store only (scan (b)
  exempts the store module explicitly, named in the allowlist
  until L4 decides).
- 222 implementors × bespoke child fields: the mechanical part
  (Box→Id field rewrites) is greppable; budget one layer per
  family (action model, avm2 model, graph clauses) rather than
  one big-bang commit.
- Generated-name determinism: confirm no output path embeds
  addresses/`HashMap` iteration order before L4 (§3e audit).
- `GraphPartRef`/`SharedActions` Rc cells are *sharing* cells,
  not item trees; they may survive the migration if the scan
  shows no clone-through them. The bar is clone-impossibility
  for items, not Rc abolition.
- Effort shape: L0 small; L1–L3 are the bulk (field-type churn
  across ~450 files touched by `Box<dyn GraphTargetItem>` and
  `Rc<dyn GraphSourceItem>`); L4 deletions are mostly mechanical
  once ids are universal. No estimate committed until L0 lands
  and the allowlist count is exact.
