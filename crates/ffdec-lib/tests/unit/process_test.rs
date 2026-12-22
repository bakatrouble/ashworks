// SPDX-License-Identifier: LGPL-3.0-or-later
//! `processIfs` continue hoisting,
//! `checkContinueAtTheEnd`, `processSwitches`
//! continue-to-break conversion, `fixSwitchEnd`, and
//! `processSubBlk` push replacement.

use ffdec_lib::graph::graph::fix_switch_end::fix_switch_end;
use ffdec_lib::graph::graph::new_graph_context;
use ffdec_lib::graph::graph::process_ifs::check_continue_at_the_end;
use ffdec_lib::graph::graph::process_ifs::process_ifs;
use ffdec_lib::graph::graph::process_ifs::process_sub_blk;
use ffdec_lib::graph::graph::process_switches::process_switches_with_loop;
use ffdec_lib::graph::graph_target_item::GraphTargetItem;
use ffdec_lib::graph::item_arena::ItemId;
use ffdec_lib::graph::item_arena::alloc_current;
use ffdec_lib::graph::item_arena::current_arena;
use ffdec_lib::graph::item_arena::id_from_box;
use ffdec_lib::graph::item_arena::ids_from_boxes;
use ffdec_lib::graph::item_arena::open_unit;
use ffdec_lib::graph::item_arena::with_item;
use ffdec_lib::graph::loop_::Loop;
use ffdec_lib::graph::model::break_item::BreakItem;
use ffdec_lib::graph::model::continue_item::ContinueItem;
use ffdec_lib::graph::model::if_item::IfItem;
use ffdec_lib::graph::model::integer_value_item::IntegerValueItem;
use ffdec_lib::graph::model::push_item::PushItem;
use ffdec_lib::graph::model::switch_item::SwitchItem;
use ffdec_lib::graph::model::switch_item::SwitchItemArgs;
use ffdec_lib::graph::model::true_item::TrueItem;
use ffdec_lib::graph::unit_arena::must_rc;

fn boxed(item: impl GraphTargetItem + 'static) -> Box<dyn GraphTargetItem> {
    Box::new(item)
}

fn cont(loop_id: i64) -> Box<dyn GraphTargetItem> {
    boxed(ContinueItem::new(None, None, None, loop_id))
}

fn ensure_unit() {
    if current_arena().is_none() {
        let (_arena, guard) = open_unit();
        std::mem::forget(guard);
    }
}

fn id(boxed: Box<dyn GraphTargetItem>) -> ItemId {
    ensure_unit();
    id_from_box(boxed).expect("unit arena installed")
}

fn ids(boxes: Vec<Box<dyn GraphTargetItem>>) -> Vec<ItemId> {
    ensure_unit();
    ids_from_boxes(boxes)
}

fn brk(loop_id: i64) -> Box<dyn GraphTargetItem> {
    boxed(BreakItem::new(None, None, None, loop_id))
}

fn if_item(
    on_true: Vec<Box<dyn GraphTargetItem>>,
    on_false: Vec<Box<dyn GraphTargetItem>>,
) -> Box<dyn GraphTargetItem> {
    boxed(IfItem::new(
        None,
        None,
        None,
        id(boxed(TrueItem::new(None, None, None))),
        ids(on_true),
        ids(on_false),
    ))
}

fn as_if(item: &dyn GraphTargetItem) -> &IfItem {
    item.as_any()
        .downcast_ref::<IfItem>()
        .unwrap_or_else(|| panic!("expected IfItem"))
}

#[test]
fn process_ifs_hoists_shared_continue() {
    let mut graph = new_graph_context(None, None, Vec::new(), 0);
    let mut list = ids(vec![if_item(vec![cont(7)], vec![cont(7)]), cont(99)]);
    process_ifs(&mut graph, &mut list);
    assert_eq!(list.len(), 3);
    let list0_rc = must_rc(list[0]);
    let ifi = as_if(&**list0_rc);
    // Java phase A moves onTrue's continue out and re-inserts
    // onFalse's after the if; the hoisted duplicate-continue
    // phase then drops onFalse's in-branch continue too via
    // the shared-continue hoist — net: both branches empty.
    assert_eq!(ifi.on_true.len(), 0);
    assert_eq!(ifi.on_false.len(), 0);
    // Hoisted continue sits right after the if.
    assert!(
        with_item(list[1], |item| item
            .as_any()
            .downcast_ref::<ContinueItem>()
            .is_some())
        .unwrap_or_default()
    );
    assert!(
        with_item(list[2], |item| item
            .as_any()
            .downcast_ref::<ContinueItem>()
            .is_some())
        .unwrap_or_default()
    );
}

/// Java `processIfs` guards the break-after-if
/// phase with `!onTrue.isEmpty()` (Graph.java:3550-3551:
/// after `list.get(i + 1) instanceof BreakItem` and
/// `onFalse.isEmpty()`). An empty onTrue (e.g. after an
/// earlier phase popped its only continue) must be skipped,
/// not indexed at `len - 1`.
#[test]
fn process_ifs_empty_on_true_before_break_does_not_panic() {
    let mut graph = new_graph_context(None, None, Vec::new(), 0);
    let mut list = ids(vec![if_item(vec![], vec![]), brk(7)]);
    process_ifs(&mut graph, &mut list);
    assert_eq!(list.len(), 2, "if and break stay in place");
    let list0_rc = must_rc(list[0]);
    let ifi = as_if(&**list0_rc);
    assert!(ifi.on_true.is_empty() && ifi.on_false.is_empty());
    assert!(
        with_item(list[1], |item| item
            .as_any()
            .downcast_ref::<BreakItem>()
            .is_some())
        .unwrap_or_default()
    );
}

#[test]
fn check_continue_at_the_end_removes_trailing_match() {
    let graph = new_graph_context(None, None, Vec::new(), 0);
    let loop_ref = Loop::new(5, None, None);

    let mut commands = ids(vec![
        boxed(TrueItem::new(None, None, None)),
        cont(5),
        cont(5),
    ]);
    check_continue_at_the_end(&graph, &mut commands, &loop_ref);
    assert_eq!(commands.len(), 1);
    assert!(
        with_item(commands[0], |item| item
            .as_any()
            .downcast_ref::<TrueItem>()
            .is_some())
        .unwrap_or_default()
    );

    // All-continues list: Java's scan + removal loop + final
    // pop removes both (traced against Graph.java).
    let mut commands = ids(vec![cont(5), cont(5)]);
    check_continue_at_the_end(&graph, &mut commands, &loop_ref);
    assert_eq!(commands.len(), 0);

    // Different loop id: untouched.
    let mut commands = ids(vec![cont(9)]);
    check_continue_at_the_end(&graph, &mut commands, &loop_ref);
    assert_eq!(commands.len(), 1);
}

#[test]
fn process_switches_turns_case_continue_into_break() {
    let mut graph = new_graph_context(None, None, Vec::new(), 0);
    let switch_loop = Loop::new(3, None, None);
    let switch = SwitchItem::new(SwitchItemArgs {
        dialect: None,
        instruction: None,
        line_start_ins: None,
        loop_: switch_loop.clone(),
        switched_object: id(boxed(IntegerValueItem::new(None, None, None, 0))),
        case_values: ids(vec![boxed(IntegerValueItem::new(None, None, None, 1))]),
        case_commands: vec![ids(vec![cont(42)])],
        values_mapping: vec![0],
    });
    let mut list = ids(vec![boxed(switch)]);
    process_switches_with_loop(&mut graph, &mut list, 42);
    let list0_rc = must_rc(list[0]);
    let swi = list0_rc
        .as_any()
        .downcast_ref::<SwitchItem>()
        .expect("SwitchItem");
    // Continue(42) became Break(switch loop 3), then
    // fixSwitchEnd dropped the trailing case break.
    assert!(swi.case_commands[0].is_empty());
}

#[test]
fn fix_switch_end_drops_trailing_break() {
    let mut graph = new_graph_context(None, None, Vec::new(), 0);
    let switch_loop = Loop::new(3, None, None);
    let mut switch = SwitchItem::new(SwitchItemArgs {
        dialect: None,
        instruction: None,
        line_start_ins: None,
        loop_: switch_loop,
        switched_object: id(boxed(IntegerValueItem::new(None, None, None, 0))),
        case_values: ids(vec![boxed(IntegerValueItem::new(None, None, None, 1))]),
        case_commands: vec![ids(vec![boxed(TrueItem::new(None, None, None)), brk(3)])],
        values_mapping: vec![0],
    });
    fix_switch_end(&mut graph, &mut switch);
    assert_eq!(switch.case_commands[0].len(), 1);
    let arena = current_arena().expect("unit arena");
    assert!(
        arena
            .borrow()
            .get(switch.case_commands[0][0])
            .as_any()
            .downcast_ref::<TrueItem>()
            .is_some()
    );
}

#[test]
fn process_sub_blk_replaces_push_value() {
    let _graph = new_graph_context(None, None, Vec::new(), 0);
    let push = PushItem::new(alloc_current(boxed(IntegerValueItem::new(
        None, None, None, 41,
    ))));
    let if_id = id(if_item(vec![boxed(push)], vec![]));
    let replacement = IntegerValueItem::new(None, None, None, 7);
    let replaced = process_sub_blk(if_id, Some(id(boxed(replacement))));
    assert!(replaced);
    let if_rc = must_rc(if_id);
    let ifi = as_if(&**if_rc);
    let top_id = ifi.on_true[0];
    // Replacement (IntegerValue 7) now wraps the pushed value
    // as its base value.
    let arena = current_arena().expect("unit arena");
    assert!(
        arena
            .borrow()
            .get(top_id)
            .as_any()
            .downcast_ref::<IntegerValueItem>()
            .is_some()
    );
    let inner_id = arena
        .borrow()
        .get(top_id)
        .base()
        .value
        .expect("wrapped value");
    assert!(
        with_item(inner_id, |item| item
            .as_any()
            .downcast_ref::<IntegerValueItem>()
            .is_some())
        .unwrap_or(false)
    );
}
