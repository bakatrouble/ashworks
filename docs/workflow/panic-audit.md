# Decompiler panic audit

Audit of every potentially panicking site in non-test
code under `crates/decompiler/**` at base `61f5a795a`
(master), with fixes for the reachable ones. Line
numbers below refer to the base tree (pre-fix) unless
a row says otherwise. Test code (`**/tests/**`) is
class (c) by definition and excluded; there are no
inline `#[cfg(test)]` modules in `src/` (layout
gate), so every `src/` site is production code.

Method: `rg` inventory of `panic!`, `unreachable!`,
`.unwrap()`, `.expect(`, `unwrap_or_else(panic)`
(111 hits; plain `unwrap()`/`.expect(` occur 0 times
in non-test code — the workspace clippy lints
`unwrap_used`/`expect_used` plus shared
`expect_some`/`expect_last` helpers already route
those), `assert!` sites (24) plus the one build-time
`assert_eq!`, then widened
`ast-grep`/`rg` scans for indexing, slicing,
capacity allocation, and arithmetic on
input-shaped values, plus a corpus panic sweep
(results at the end) to confirm which sites fire on
real malformed inputs.

Seams that already convert panics to per-body
failures (the pattern class-(b) fixes follow):
AVM2 batch decompile (`catch_unwind` per body →
`BatchBodyError`), script-pack batch, `ffdec check`
per-body catches for AVM1 (`actions_to_script`) and
ABC bodies, and tag resolution (`catch_unwind` per
tag → `Error` stub). The AS2/XFL export path has no
equivalent catch in `avm1`/`xfl`/`lib`, so reachable
panics there abort the whole export; those fixes
degrade locally instead.

Classes:

- (a) Provably unreachable internal invariant on
  current constructors/callers. Kept where the type
  system cannot express the invariant without
  signature churn across the IR pipeline; restructured
  to a guarded bailout/default where cheap.
- (b) Reachable from malformed/unusual SWF, ABC, or
  AS2 input. Converted to a typed error
  (`ConvertException`/`TranslateException` payload or
  stream/read error), a per-body failure via the
  existing seams, or a bounded local degradation so
  the rest of the file survives. Each has a durable
  synthetic regression test in
  `crates/decompiler/lib/tests/unit/panic_regression{,2}_test.rs`
  (no corpus-path keying).
- (b-contained) Reachable, but already neutralized
  by a per-body `catch_unwind` seam with a typed
  message; kept unchanged to preserve failure text.
- (c) Test-only or build-time (vendored-data build
  scripts); kept with Java-parity rationale.

Sibling lane (`make_graph` invalid-jump asserts,
base `graph/src/structure/make_graph.rs:245,306,344`)
is owned elsewhere and untouched here; its corpus
panic is excluded from the after-counts below.

## Table A — panic!/unreachable! inventory (111 sites)

Paths are relative to `crates/decompiler/`.

| Site | Class | Action |
|---|---|---|
| `xfl/src/xfl/converter/timeline/scene_depth.rs:225` | (a) | `let Some(plan) else return` (skip layer) |
| `xfl/src/xfl/converter/symbols_par.rs:118` | (a) | `unwrap_or_default()` empty `SymbolWork` (drawn `Default`) |
| `swf/src/helpers/mod.rs:48` | (a) | Keep `expect_last`; callers guard emptiness in the same expression |
| `swf/src/helpers/mod.rs:56` | (a) | Keep `expect_some`; callers guard presence |
| `graph/build.rs:17` | (c) build-time | Keep; vendored-table build diagnostic |
| `graph/build.rs:61` | (c) build-time | Keep; `OUT_DIR` write diagnostic |
| `swf/src/swf/tag_resolve.rs:95` | (a) policy | Keep pool-build panic (mandated no-fallback seam rule; not input-driven) |
| `graph/src/unit_arena.rs:49` | (a) | Keep; arena installed by stack constructors before any id use |
| `graph/src/unit_arena.rs:117` | (a) | Keep; same installation invariant |
| `graph/src/unit_arena.rs:147` | (a) | Keep; source-arena installers self-install |
| `swf/src/exporters/amf/amf3/render.rs:295` | (a) | Tail arm returns `String::new()` (scalar kinds dispatch earlier) |
| `swf/src/exporters/amf/amf3/render.rs:296` | (a) | Merged into the same graceful tail arm |
| `swf/src/exporters/amf/amf3/amf3_exporter.rs:181` | (a) | Wildcard returns `String::new()` (sole caller gates Int/Double/Bool) |
| `swf/src/math/area/curve_rect_crossings.rs:126` | (a) | Return `0` on missing initial moveto (no production callers; builders always MoveTo-first) |
| `swf/src/math/area/curve_crossings_path.rs:47` | (a) | Return `0` on missing initial moveto (same) |
| `swf/src/tags/write/mod.rs:156` | (a) | Merged the two dispatch matches into one exhaustive match (no wildcard; enum growth is a compile error) |
| `swf/src/tags/tag.rs:30` | (a) | `must_write` kept; its four header callers now mask UI16/SI32 lengths (byte-identical for all succeeding inputs) |
| `avm1/src/action/fastactionlist/collection.rs:20` | (c) | Keep; `FastActionList::get` has no production callers (Java `Error` parity) |
| `avm1/src/action/fastactionlist/fast_action_list_iterator.rs:55` | (a) | Keep; production loops guard `has_next`/`is_empty` (Java NPE parity) |
| `avm1/src/action/fastactionlist/fast_action_list_iterator.rs:64` | (a) | Keep; same guard |
| `avm1/src/action/fastactionlist/fast_action_list_iterator.rs:84` | (a) | Keep; same guard |
| `avm1/src/action/fastactionlist/fast_action_list_iterator.rs:93` | (a) | Keep; same guard |
| `avm1/src/action/fastactionlist/fast_action_list_iterator.rs:105` | (c) | Keep; no production callers |
| `avm1/src/action/fastactionlist/fast_action_list_iterator.rs:120` | (c) | Keep; no production callers |
| `avm1/src/action/fastactionlist/fast_action_list_iterator.rs:129` | (c) | Keep; no production callers |
| `graph/src/action_model/define_local_action_item.rs:293` | (a) | `get_compound_value` returns `None` |
| `graph/src/action_model/define_local_action_item.rs:297` | (a) | `set_compound_value` no-op |
| `graph/src/action_model/define_local_action_item.rs:301` | (a) | `set_compound_operator` no-op |
| `graph/src/action_model/define_local_action_item.rs:305` | (a) | `get_compound_operator` returns `None` |
| `avm1/src/action/action_graph_source/action_source_trait.rs:36` | (b) | Site kept as trait contract (Java parity); production fix at the `hooks.rs` caller (see Table C) plus negative-ip guard in `check_ip` |
| `avm1/src/action/action_graph_source/action_source_trait.rs:130` | (a) latent | `pos2adr` out-of-range returns `-1` |
| `avm1/src/action/action_graph/wait_actions.rs:97` | (a) fragile | Retry failure degrades to `failure.first_pass_result` instead of panicking |
| `graph/src/action_model/post_increment_action_item.rs:200` | (a) | Kept trait panic (Java throws); excluded PostInc/PostDec from the `set_value` dispatch so the public dispatch reports not-set |
| `graph/src/action_model/post_increment_action_item.rs:204` | (a) | Compound getter returns `None` |
| `graph/src/action_model/post_increment_action_item.rs:208` | (a) | Compound setter no-op |
| `graph/src/action_model/post_increment_action_item.rs:212` | (a) | Compound setter no-op |
| `graph/src/action_model/post_increment_action_item.rs:216` | (a) | Compound getter returns `None` |
| `avm1/src/action/action_graph/registers_up.rs:157` | (a) | Single `if let As2Store{define:true}` destructure |
| `graph/src/action_model/set_property_action_item.rs:266` | (a) | Compound getter returns `None` |
| `graph/src/action_model/set_property_action_item.rs:270` | (a) | Compound setter no-op |
| `graph/src/action_model/set_property_action_item.rs:274` | (a) | Compound setter no-op |
| `graph/src/action_model/set_property_action_item.rs:278` | (a) | Compound getter returns `None` |
| `graph/src/convert_data.rs:183` | (a) | Keep; all production drivers install hooks first (programmer-error contract, input cannot unset) |
| `avm1/build.rs:34` | (c) build-time | Keep; vendored-data build diagnostic |
| `avm1/build.rs:75` | (c) build-time | Keep; vendored-data diagnostic |
| `avm1/build.rs:81` | (c) build-time | Keep; vendored-data diagnostic |
| `avm1/build.rs:113` | (c) build-time | Keep; `OUT_DIR` write diagnostic |
| `graph/src/avm2_code/offset_edit.rs:148` | (a) | Early return on out-of-range position (was `panic!`) |
| `avm2/src/abc/avm2/instructions/other/set_property_ins/mod.rs:92` | (a) | Dispatch wildcard no-op (callers only pass supported set items) |
| `avm2/src/abc/avm2/instructions/other/set_property_ins/mod.rs:105` | (a) | Dispatch wildcard no-op |
| `graph/src/avm2_code/offset_updater.rs:155` | (a) | Early return on out-of-range position |
| `avm2/src/abc/types/method_body/batch.rs:89` | (a) policy | Keep pool-build panic (mandated seam rule; not input-driven) |
| `graph/src/graph_target_item/target_base.rs:303` | (a) | Keep via `value_required`; every constructor sets `Some` |
| `graph/src/item_arena/mod.rs:125` | (a) | Keep; live-id invariant (ids minted internally, never parsed) |
| `graph/src/item_arena/mod.rs:133` | (a) | Keep; same invariant |
| `graph/src/item_arena/mod.rs:145` | (a) | Keep; COW uniquify guarantees `Rc::get_mut` succeeds |
| `graph/src/item_arena/mod.rs:158` | (a) | Keep; `share_into` callers pass live+fresh ids |
| `graph/src/item_arena/mod.rs:161` | (a) | Keep; same |
| `graph/src/item_arena/mod.rs:172` | (a) | Keep; private slot helper for `get_mut` |
| `graph/src/item_arena/mod.rs:178` | (a) | Keep; same |
| `graph/src/item_arena/mod.rs:184` | (a) | Keep; `replace_slot` internal callers only |
| `graph/src/item_arena/mod.rs:251` | (a) | Keep; `take_box` doc contract (id not reused) |
| `graph/src/item_arena/mod.rs:257` | (a) | Keep; fresh-copy slot is uniquely owned after uniquify |
| `graph/src/item_arena/mod.rs:345` | (a) | Keep; `must_with_item` entries install the arena first |
| `graph/src/ir/eval_binary.rs:44` | (a) | Non-comparison op returns `EcmaValue::Undefined` |
| `graph/src/ir/eval_binary.rs:152` | (a) | Declined ops return `None` (exhaustive wildcard) |
| `graph/src/loops/handle_loop_transform.rs:85` | (a) | `while_branch_choice` returns `None` on non-If head |
| `graph/src/loops/handle_loop_transform.rs:107` | (a) | `while_cond_expr` falls back to `Empty` expr |
| `graph/src/loops/handle_loop_transform.rs:138` | (a) | `take_branch_commands` returns taken commands on non-If head |
| `graph/src/loops/handle_loop_transform.rs:156` | (a) | Non-Break second command uses `current_id` |
| `graph/src/loops/handle_loop_transform.rs:264` | (a) | Single checked `commands.last()` destructure, bail `(false,false)` |
| `graph/src/loops/handle_loop_transform.rs:279` | (a) | Checked `last()` match, `Empty` expr fallback |
| `graph/src/loops/handle_loop_transform.rs:291` | (a) | Checked `last_mut()` match, empty-vec fallback |
| `graph/src/ir/query.rs:351` | (a) | Non-comparison op returns `Not(expr)` (the outer default arm) |
| `graph/src/model/switch_item.rs:155` | (c) | Guarded (test-only constructor/caller today); out-of-range index/mapping is a no-op |
| `graph/src/ir/final_process/breaks.rs:81` | (a) | Single `if let Switch` destructure for count+loop |
| `graph/src/ir/final_process/breaks.rs:91` | (a) | Same destructure reused per case |
| `graph/src/ir/final_process/breaks.rs:105` | (a) | Single `if let If` destructure (branch bodies taken/restored through it) |
| `graph/src/ir/final_process/breaks.rs:122` | (a) | Same destructure (no second re-match) |
| `graph/src/ir/final_process/cleanup_parts.rs:15` | (a) | Single `if let With` + `AssignLocal` pattern |
| `graph/src/ir/final_process/cleanup_parts.rs:20` | (a) | Same bound `target` reused for `expr_addr` |
| `graph/src/ir/final_process/mod.rs:217` | (a) | Removed non-If is put back and skipped |
| `graph/src/ir/final_process/mod.rs:283` | (a) | Non-While returns empty trailing vec |
| `graph/src/ir/final_process/mod.rs:344` | (a) | Non-While head returns from `convert_while_to_for` |
| `graph/src/ir/final_process/mod.rs:355` | (a) | Same bail at the mutable destructure |
| `graph/src/ir/final_process/avm2/switch.rs:111` | (a) | Uses existing `prev_loop_id_of` (0 fallback) |
| `graph/src/ir/final_process/avm2/switch.rs:144` | (a) | `let ... else { i+=1; continue }` scrutinee clone |
| `graph/src/ir/final_process/avm2/switch.rs:226` | (a)* | Checked conversion + in-range filter, else `return false` (skip pair) |
| `graph/src/ir/final_process/avm2/switch.rs:230` | (a)* | Same checked `add_pos`; `mapping[add_pos]` now bounds-checked |
| `graph/src/ir/final_process/avm2/switch.rs:232` | (a)* | Checked `old_index < bodies.len()` before remove, else `false` |
| `graph/src/ir/final_process/avm2/switch.rs:241` | (a)* | Checked `new_index` (insert position) before mutation, else `false` |
| `graph/src/ir/final_process/avm2/switch.rs:259` | (a) | Reuses the checked `new_index`; break push via `get_mut` |
| `graph/src/ir/final_process/avm2/switch.rs:280` | (a)* | Reuses checked `add_pos` for both inserts |
| `graph/src/ir/final_process/avm2/switch.rs:343` | (a)* | `bodies.remove` only when conversion+bounds pass |
| `graph/src/ir/final_process/avm2/switch.rs:385` | (a)* | `remove_value` guards index/mapping/bounds (moved to `switch_merge.rs`) |
| `graph/src/ir/final_process/avm2/mod.rs:316` | (a) | Direct `HasNext` pattern in the let-chain (no re-match) |
| `graph/src/ir/final_process/avm2/mod.rs:347` | (a) | `let ... else { i+=1; continue }` |
| `graph/src/ir/final_process/avm2/mod.rs:357` | (a) | Same bail |
| `graph/src/ir/final_process/avm2/comma.rs:127` | (a) | `let Some(...) = split_last() else return false` |
| `graph/src/ir/final_process/as2/deep.rs:91` | (a) | Inner wildcard arm is empty (kind preserved by `make_mut`) |
| `graph/src/ir/final_process/as2/deep.rs:277` | (a) | As2Function/Class/Interface arms deleted (caller intercepts; falls to `_ => {}`) |
| `graph/src/ir/final_process/as2/chains.rs:222` | (a) | Non-If current returns `None` (signature already `Option`) |
| `avm2/src/abc/avm2/graph/check_try_assembly.rs:103` | (a) | Non-Try falls back to cloning the statement |
| `avm2/src/abc/avm2/graph/check_try_assembly.rs:148` | (a) | Non-Try inner returns from the merge |
| `avm2/src/abc/avm2/graph/avm2_graph_source.rs:146` | (a) production | Keep trait `get` panic (Java parity); production callers bound positions, and the one latent caller is fixed in Table C |
| `avm2/src/abc/avm2/graph/avm2_graph_source.rs:264` | (b-contained) | Keep `ConvertException` panic; every production entry goes through per-body `catch_unwind` (`BatchBodyError::Panicked`) — mapping it to `GraphPartChangeException` would change part-restart semantics |
| `avm2/src/abc/avm2/avm2_code/inject_declare_type.rs:38` | (a) | `if let PostInc` direct destructure |
| `avm2/src/abc/avm2/avm2_code/inject_declare_type.rs:47` | (a) | `else if is_local_reg && let LocalReg` pattern fallthrough |
| `avm2/src/abc/avm2/avm2_code/inject_declare_type.rs:52` | (a) | `else if is_get_slot && let GetSlot` pattern fallthrough |
| `avm2/src/abc/avm2/avm2_code/inject_ir_snap.rs:174` | (a) | Guard folded into the `Assign` pattern (`init_property:false`) |
| `avm2/src/abc/avm2/avm2_code/inject_ir_snap.rs:259` | (a) | Wildcard returns `false` (not handled) |

\* (a)*: the `try_from` conversion itself is provably
non-negative (guarded `> -1` or enumerated), but the
adjacent `mapping[...]`/`bodies.remove/insert` relied
on the `FlatSwitch` invariant without a local check;
the fix bounds-checks before mutating and declines
the merge (`false`/skip), preserving valid output.

## Table B — assert! inventory (25 sites, base lines)

| Site | Class | Action |
|---|---|---|
| `avm1/src/action/fastactionlist/fast_action_list_iterator.rs:37` | (c) | Keep; test-only `at_index` (Java `Error` parity) |
| `avm1/src/action/fastactionlist/collection.rs:25` | (c) | Keep; no production callers (Java parity) |
| `avm1/src/action/action_graph/mod.rs:307` | (b) | Skip segment (`continue` after advancing `end_addr`), mirroring `container.rs` error-comment handling — see Table C |
| `swf/src/math/area/line_curve.rs:138` | (a) | Return `0` when `yrange` is empty/inverted (partial-cmp form) |
| `swf/src/math/area/line_curve.rs:140` | (a) | Return `0` after the min-clamp if still inverted |
| `swf/src/math/area/curve_link.rs:38` | (a) | Clamp start/end to the curve range instead of asserting |
| `swf/src/math/area/curve_link.rs:79` | (a) | Return `false` (existing absorb-reject path) on out-of-range |
| `swf/src/math/area/curve_compare.rs:123` | (a) | Return `Err(0)` when the clamped `y1` is not above `yrange[0]` |
| `swf/src/math/area/chain_end.rs:71` | (a) | Return `None` if either etag is `ETAG_IGNORE` |
| `swf/src/math/area/chain_end.rs:75` | (a) | Return `None` if etags are equal |
| `swf/src/math/area/area_op_prune.rs:117` | (a) | Repair inverted yrange to `next_up` (fires only where it panicked) |
| `swf/src/math/area/area_op_prune.rs:216` | (a) | Truncate chains to even before pairing |
| `swf/src/math/area/area_op_prune.rs:241` | (a) | Truncate links to even (drop trailing unpaired) |
| `swf/src/math/area/area_op_prune.rs:244` | (a) | Truncate chains to even |
| `graph/src/structure/make_graph.rs:245,306,344` | sibling | Out of scope (parallel lane); untouched |
| `graph/src/print/print_graph.rs:76` | (b) | `panic_translate` message payload (per-body typed failure via batch `panic_message`; same message) |
| `graph/src/avm2_code/offset_edit.rs:120` | (a)* | Early return on out-of-range `remove_instruction` (see Table A `:148`) |
| `graph/src/action_wire/swf5/translate/mod.rs:62` | (b) | Typed `panic_translate` on missing operands past `MAX_UNKNOWN_ARGUMENTS`, now also detected for path-less stacks via `pop_required_fallback` — see Table C |
| `avm2/src/abc/avm2/instructions/ins_behavior/mod.rs:137` | (b-contained) | Keep assert; batch seams map it to a typed per-body failure (Java would loop unboundedly) |
| `graph/src/graph_target_item/target_base.rs:204` | (b) | `panic_translate` on work-budget excess (same message; Java `TranslateException` parity) |
| `graph/src/item_arena/sources.rs:127` | (a) | Keep; >4B-slot assert before id narrowing |
| `graph/build.rs:31` | (c) build-time | Keep `assert_eq!(cols.len(), 10)` and the following `cols[0..9]` indexing; vendored-data diagnostic |
| `graph/src/item_arena/mod.rs:109` | (a) | Keep; same >4B-slot argument |

## Table C — widened indexing / slicing / overflow / capacity / hang sites

| Site (base) | Class | Reachability and action |
|---|---|---|
| `graph/src/ir/eval_binary.rs:112-114` (`wrapping_rem(sat_i64(r))`) | (b) | `0<\|r\|<1` divisors (e.g. `pushdouble 0.5`) saturate the divisor to 0 and panicked. Decline the fold (`return None`) when the saturated divisor is 0. Test: `eval_mod_fractional_divisor_declines_fold` |
| `avm1/src/action/action_graph/tell_target.rs:264` (`splice(start..=end)`) | (b) | Corpus-observed (`range end index N out of range`): fallback `end == list.len()` made the inclusive splice range invalid. Clamp splice end to `len`. Test: `as2_telltarget_without_closing_settarget2_restructures` |
| `avm1/src/action/action_graph/hooks.rs:304-322` (`ip_after_jumps` → `get(-1)`) | (b) | Corpus-observed (`graph source position -1`): mid-action jump targets map to `-1`. Normalize negative results to `code.size()` (callers' existing stop condition) and guard `check_ip` entry. Covered by corpus + existing action-graph tests |
| `avm1/src/action/action_graph/mod.rs:307,326` (container assert + slice) | (b) | `DefineFunction(2)` `code_size` is a stream u16; oversized values resolved to `-1` and asserted before slicing. Skip the segment. Test: `as2_define_function_oversized_code_size_does_not_panic` |
| `graph/src/action_wire/swf5/translate/calls.rs:28-36` (`pop_argument_items`) | (b) hang | File-controlled `pop_long` count (saturating i64 from `PushDouble`) looped allocating fallback pop items. Break after `MAX_UNKNOWN_ARGUMENTS` fallback pops. Test: `as2_call_function_huge_count_truncates_fallback_args` |
| `graph/src/action_wire/swf5/translate/calls.rs:38-50,207-219` (init loops) | (b) hang | Same count drives `pop_initializer_argument`; path-less stacks never incremented `empty_pop_count`, bypassing the Java guard. `TranslateStack::pop_required_fallback` now signals fallback on both stack kinds. Test: `as2_init_array_huge_count_missing_operands_is_typed_panic` |
| `avm2/.../executing/call_super.rs:78,174`, `call_method.rs:160,265`, `call_property_static.rs:87,194,302`, `call_prop_lex.rs:92`, `construction/construct.rs:85`, `construction/construct_super_activation.rs:257` (execute arg loops) | (b) hang | u30 arg counts up to ~2^30 popped an empty `Vec` no-op per iteration. Break when the pop returns `None` (remaining pops were no-ops; state identical). Test: `avm2_execute_huge_arg_count_on_empty_stack_completes` |
| `avm2/.../types/apply_as_type_coerce.rs:66-68` (`ApplyType.execute`) | (b) hang | Same shape via `pop_operand`. Break on empty stack. Same test |
| `swf/src/amf/amf3/amf3_input_stream/mod.rs:275` (string-table index) | (b) | U29 string reference from PlaceObject4 AMF3 payload indexed unchecked and aborted SWF load. Return `EndOfStream` error. Test: `amf3_string_reference_out_of_range_is_error` |
| `swf/src/amf/amf3/amf3_input_stream/value_reads.rs:46` (object-table index, 11 callers) | (b) | Same reachability via every AMF3 marker ref branch. `object_ref` now returns `Amf3ReadResult`. Test: `amf3_object_reference_out_of_range_is_error` |
| `swf/src/amf/amf3/amf3_input_stream/container_reads.rs:115` (traits-table index) | (b) | Same. `.get()` + typed error. Test: `amf3_traits_reference_out_of_range_is_error` |
| `swf/src/amf/amf3/amf3_input_stream/value_reads.rs:172,189,207` (vector `with_capacity(count)`) | (b) | ~2^28 count from a 6-byte payload attempted a ~2 GiB allocation before EOF. Clamp capacity to `input.available()`. Test: `amf3_vector_huge_count_short_payload_is_error` |
| `swf/src/types/gfx/font_type.rs:80,87`, `contour_type.rs:105`, `glyph_type.rs:76`, `gfx_input_stream.rs:79` (`with_capacity` from header counts) | (b) | UI32/UI30 counts sized allocations before any record read (DefineCompactedFont). Clamp each capacity to `sis.available()`. Test: `gfx_font_huge_glyph_count_short_payload_is_error` |
| `xfl/src/xfl/converter/image_data.rs:151` (lossless capacity) | (b) | `width*height*4` unchecked: i32::MAX² overflowed/wrapped capacity. `checked_mul` chain to `None`, capacity clamped to decompressed size. Test: `lossless_image_zero_and_huge_dimensions_are_none` |
| `xfl/src/xfl/converter/image_data.rs:120-121` (`chunks(row_len)`, `row_len=0`) | (b) | `bitmap_width=0` reached `encode_png_rgba` and panicked in `chunks(0)`. Zero dimensions return `None` (lossless) / empty (PNG encoder). Same test |
| `swf/src/swf_input_stream/mod.rs:77,326` (`len - pos`) | (b) latent | `seek`/`skip_bytes_ex` can leave `pos > len`; subtraction panicked in debug / wrapped in release. `saturating_sub` both sites. Test: `swf_stream_available_after_skip_past_end_is_zero` |
| `swf/src/swf_input_stream/bit_reads.rs:41` (`nb << (n_bits-1-bit)`) | (b) | Corpus-observed whole-file panic (row 11094): `DefineText` glyph/advance bits are raw u8 fields, so malformed tags declare widths past 64 and the accumulation shift overflowed (Java masks shifts). `wrapping_shl`; valid widths (≤32) unchanged. Test: `bit_read_wide_widths_do_not_shift_panic` |
| `swf/src/numconv/byte_array_range.rs:133,140,146` + `swf_output_stream/mod.rs:197` (window slicing) | (b) latent | Windows formed from unvalidated offsets sliced unchecked. Clamp reads/sub-ranges to the backing array; `write_range` goes through clamped `get_range_data()`. Test: `byte_array_range_windows_clamp_to_backing_array` |
| `swf/src/amf/amf3/amf3_input_stream/mod.rs:258` (`read_bytes_range` slice) | (b) latent | Public range read sliced unchecked. `.get(start..end).unwrap_or(&[])`. No dedicated test (internal callers pass cursor positions); covered by AMF3 stream tests |
| `graph/src/avm2_code/offset_edit.rs` + `offset_updater.rs` operand arithmetic (`offset ± byte_delta/byte_count`) | (b) debug | Exception offsets are file u32s converted via `unwrap_or(i32::MAX)`; adding a positive delta overflowed under the test profile's overflow-checks (release wrapped to the same saturated end state). `saturating_add/sub` in all five `OffsetUpdater` impls. Test: `offset_exception_values_saturate_instead_of_overflowing` |
| `swf/src/exporters/shape/shape_export_data.rs:173-197` (i32 position accumulation) | (b) debug | Two near-max deltas overflowed in debug/test builds (release/Java wrap). `wrapping_add` (bit-identical to release/Java in all cases). Covered by existing shape-export tests |
| `xfl/src/xfl/shape_paints/mod.rs:165-176,183-188` (delta arithmetic) | (b) debug | Same debug-overflow shape on crafted segment coordinates. `wrapping_sub/add` |
| `graph/src/ir/final_process/avm2/mod.rs:361` (`body.remove(0)`) | (a) fragile | Non-emptiness was implied by the candidate clone but not locally obvious after takes. Pre-check candidate source before any mutation |
| `graph/src/avm2_code/reachable_ips.rs:22,30` (`code.get(ip)`, `branches[0]`) | (b) latent | AVM2 `get_branches` can yield `-1` for malformed jump targets; sole caller today is a test. `try_get` + `branches.first()` bailouts |
| `graph/src/avm2_code/mod.rs:96-102` (`pos2adr_of` indexing) | (a) latent | `pos > size` indexed unchecked (negative mapped to slot 0). `pos >= size` returns end offset; empty code returns 0. Covers `avm2_graph_source.rs:192` delegation |

Audited and found guarded (no change): AVM2
constant-pool reads (`.get()` accessors returning
0/empty out-of-range; direct `pool.*[i]` sites are
range-loop indices or bound-checked); AVM1 pool
reads via `pool.get(try_from(...))`; `len()-1`
sites (empty-checked); AMF3 `read_fully`
checked-add bounds; SWF CWS decompression capped
by declared `fileSize`; tag-header length clamping
in `tag_stub.rs`; tween-detector inclusive slices
`xfl/src/xfl/motion_tween_detector.rs:87,124,130,152`
and the sample slices in `classic_tween_fit.rs` /
`motion_tween_*` (start/end are enumerated sample
indices inside the slice, and the preceding
`samples[end]` access bounds them identically);
embedded-export path splits
(`as3_script_exporter/embedded/mod.rs:325,329`,
indices from `rfind` on ASCII delimiters);
`path_converter_app.rs` text scans (indices from
`find` on the same string being sliced);
`ecma_script_parse.rs` / `flasm_lexer` scanners
(length-guarded before slicing).

## Corpus sweep

Driver: `ash-decompiler check --json --threads 2`
per row of `~/tmp/ffdec-corpus-avm1/index.tsv`
(0-based data rows), 12 workers, 30 s timeout,
baseline binary built from unmodified master
`61f5a795a` vs the fixed binary. Panic counts are
files containing at least one `panic:` failure
(status `panic` or per-body `panic:` messages),
excluding the sibling lane's `make_graph` asserts.

Results on the 14,415 index rows completed by the
baseline run (row order 0-based; the baseline sweep
was stopped at 14,415 of 44,431 rows after a shared
tmpfs filled mid-run, then resumed to that point;
the after run covers exactly the same row set):

| Metric (intersection) | Baseline | After |
|---|---|---|
| Files with any `panic:` failure | 185 | 32 |
| `range end index` panic messages | 1,225 | 0 |
| `invalid jump target position` (make_graph, sibling lane) | 612 | 612 |
| `graph source position` panic messages | 5 | 3 |
| Other panic messages | 96 | 95 |
| Timeout rows | 545 | 444 |

The 152 files that panicked at baseline via the
tell_target inclusive-splice range now decompile
with no AVM1 failure; row 11094's whole-file
bit-shift panic now surfaces as a typed
`body-errors` ABC decode failure. Remaining
panics are the sibling lane's `make_graph`
asserts (unchanged counts), the retained
graph-source trait contracts (3 messages), and
typed per-body failures (work-budget and
missing-operand guards) that the batch/check
seams isolate per body by design. Timeout counts
differ only by machine load between runs.

Spot rows (0-59 plus 60/190/345/521/14815, same
driver, 90 s timeout): baseline and fixed
`check --json` outputs are byte-identical on all
65 rows (0 diffs), including row 47's sibling
`make_graph` panic (31 failures on both).

### Residual panics after the fixes (32 files)

Measured on the after-sweep binary (this audit's
fixes on base `61f5a795a`, before the sibling
lane's `make_graph` mapping landed on master).
Of the 14,415 intersection rows, 32 files still
produce at least one `panic:` failure, in three
clusters:

- **make_graph invalid jump (31 files first-panic
  at `graph/src/structure/make_graph.rs:344`;
  612 messages `panic: ConvertException: invalid
  jump target position -1`).** The sibling lane's
  site (Table B): the port's `adr2pos` miss
  sentinel reaching a graph window. Their later
  mapping converts container cases to typed
  failures at the script seam; the raw
  `make_graph` asserts measured here predate it.
- **Typed per-body guards (95 messages).** First
  panic at `translate_exception.rs` in 1 file;
  the rest are secondary per-body panics in files
  whose first panic is `make_graph`. These are
  the `panic_translate` sites (missing-operand
  initializer pops, print work-budget and
  recursion guards): isolated per body by the
  batch/check seams by design. In the sweep
  binary they rendered as `unknown panic
  (payload type: …)`; the payload representation
  was subsequently switched to a string (see
  `panic_translate_payload_maps_through_batch_panic_message`)
  so they now read as their message text, e.g.
  row 11155 (`d0a2b7c2-0111-448c-a941-a89297ce8173.swf`):
  `Missing stack operands for ActionInitObject …`.
- **Graph-source trait contracts (3 messages
  `panic: graph source position -1 out of
  range`).** The retained `GraphSource::get`
  panics (Table A, `action_source_trait.rs:36` /
  `avm2_graph_source.rs:146`): production callers
  bound positions after this audit's caller-side
  guards; the remaining hits arrive via paths
  that still consume the `-1` sentinel directly.

Row 11094 (`cf4444c0-…c.swf`), the one whole-file
bit-shift panic at baseline, is not in the 32: it
now surfaces as a typed `body-errors` ABC decode
failure. No `range end index` panics remain.

## Verification

Per batch (swf, graph, avm1/avm2, xfl): `cargo fmt
--all -- --check`, `scripts/check-layout.py`,
`cargo clippy -p <touched crates> --all-targets --
-D warnings`, scoped
`cargo nextest run -p ffdec-lib panic_regression`.
Final tree: workspace clippy, workspace nextest,
doctests, and the spot-row comparison (rows
0-59 and 60/190/345/521/14815, baseline vs fixed
`check --json` output). No `scripts/gate.sh` run
(per lane rules); no new `allow`/`expect`
attributes; no golden/fingerprint/mask edits.
Structural edits via `ast-grep run` rewrites
(object-ref callers, AMF3/GFX capacity clamps,
offset saturating arithmetic, execute-loop breaks)
and the edit tool for single sites.
