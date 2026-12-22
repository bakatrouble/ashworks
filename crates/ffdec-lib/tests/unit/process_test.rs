// SPDX-License-Identifier: LGPL-3.0-or-later
//! `processIfs` continue hoisting,
//! `checkContinueAtTheEnd`, `processSwitches`
//! continue-to-break conversion, `fixSwitchEnd`, and
//! `processSubBlk` push replacement.

use ffdec_lib::graph::graph::Graph;
use ffdec_lib::graph::graph_target_item::GraphTargetItem;
use ffdec_lib::graph::loop_::Loop;
use ffdec_lib::graph::model::break_item::BreakItem;
use ffdec_lib::graph::model::continue_item::ContinueItem;
use ffdec_lib::graph::model::if_item::IfItem;
use ffdec_lib::graph::model::integer_value_item::IntegerValueItem;
use ffdec_lib::graph::model::push_item::PushItem;
use ffdec_lib::graph::model::switch_item::SwitchItem;
use ffdec_lib::graph::model::true_item::TrueItem;

fn boxed(item: impl GraphTargetItem + 'static) -> Box<dyn GraphTargetItem> {
    Box::new(item)
}

fn cont(loop_id: i64) -> Box<dyn GraphTargetItem> {
    boxed(ContinueItem::new(None, None, None, loop_id))
}

fn ensure_unit() {
    if ffdec_lib::graph::item_arena::current_arena().is_none() {
        let (_arena, guard) = ffdec_lib::graph::item_arena::open_unit();
        std::mem::forget(guard);
    }
}

#[expect(
    clippy::expect_used,
    reason = "test helper: unit arena installed by ensure_unit above"
)]
fn id(boxed: Box<dyn GraphTargetItem>) -> ffdec_lib::graph::item_arena::ItemId {
    ensure_unit();
    ffdec_lib::graph::item_arena::id_from_box(boxed).expect("unit arena installed")
}

fn ids(boxes: Vec<Box<dyn GraphTargetItem>>) -> Vec<ffdec_lib::graph::item_arena::ItemId> {
    ensure_unit();
    ffdec_lib::graph::item_arena::ids_from_boxes(boxes)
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
    let mut graph = Graph::new(None, None, Vec::new(), 0);
    let mut list = ids(vec![if_item(vec![cont(7)], vec![cont(7)]), cont(99)]);
    graph.process_ifs(&mut list);
    assert_eq!(list.len(), 3);
    let list0_rc = ffdec_lib::graph::unit_arena::must_rc(list[0]);
    let ifi = as_if(&**list0_rc);
    // Java phase A moves onTrue's continue out and re-inserts
    // onFalse's after the if; the hoisted duplicate-continue
    // phase then drops onFalse's in-branch continue too via
    // the shared-continue hoist — net: both branches empty.
    assert_eq!(ifi.on_true.len(), 0);
    assert_eq!(ifi.on_false.len(), 0);
    // Hoisted continue sits right after the if.
    assert!(
        ffdec_lib::graph::item_arena::with_item(list[1], |item| item
            .as_any()
            .downcast_ref::<ContinueItem>()
            .is_some())
        .unwrap_or_default()
    );
    assert!(
        ffdec_lib::graph::item_arena::with_item(list[2], |item| item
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
    let mut graph = Graph::new(None, None, Vec::new(), 0);
    let mut list = ids(vec![if_item(vec![], vec![]), brk(7)]);
    graph.process_ifs(&mut list);
    assert_eq!(list.len(), 2, "if and break stay in place");
    let list0_rc = ffdec_lib::graph::unit_arena::must_rc(list[0]);
    let ifi = as_if(&**list0_rc);
    assert!(ifi.on_true.is_empty() && ifi.on_false.is_empty());
    assert!(
        ffdec_lib::graph::item_arena::with_item(list[1], |item| item
            .as_any()
            .downcast_ref::<BreakItem>()
            .is_some())
        .unwrap_or_default()
    );
}

#[test]
fn check_continue_at_the_end_removes_trailing_match() {
    let graph = Graph::new(None, None, Vec::new(), 0);
    let loop_ref = Loop::new(5, None, None);

    let mut commands = ids(vec![
        boxed(TrueItem::new(None, None, None)),
        cont(5),
        cont(5),
    ]);
    graph.check_continue_at_the_end(&mut commands, &loop_ref);
    assert_eq!(commands.len(), 1);
    assert!(
        ffdec_lib::graph::item_arena::with_item(commands[0], |item| item
            .as_any()
            .downcast_ref::<TrueItem>()
            .is_some())
        .unwrap_or_default()
    );

    // All-continues list: Java's scan + removal loop + final
    // pop removes both (traced against Graph.java).
    let mut commands = ids(vec![cont(5), cont(5)]);
    graph.check_continue_at_the_end(&mut commands, &loop_ref);
    assert_eq!(commands.len(), 0);

    // Different loop id: untouched.
    let mut commands = ids(vec![cont(9)]);
    graph.check_continue_at_the_end(&mut commands, &loop_ref);
    assert_eq!(commands.len(), 1);
}

#[test]
fn process_switches_turns_case_continue_into_break() {
    let mut graph = Graph::new(None, None, Vec::new(), 0);
    let switch_loop = Loop::new(3, None, None);
    let switch = SwitchItem::new(
        None,
        None,
        None,
        switch_loop.clone(),
        id(boxed(IntegerValueItem::new(None, None, None, 0))),
        ids(vec![boxed(IntegerValueItem::new(None, None, None, 1))]),
        vec![ids(vec![cont(42)])],
        vec![0],
    );
    let mut list = ids(vec![boxed(switch)]);
    graph.process_switches_with_loop(&mut list, 42);
    let list0_rc = ffdec_lib::graph::unit_arena::must_rc(list[0]);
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
    let mut graph = Graph::new(None, None, Vec::new(), 0);
    let switch_loop = Loop::new(3, None, None);
    let mut switch = SwitchItem::new(
        None,
        None,
        None,
        switch_loop,
        id(boxed(IntegerValueItem::new(None, None, None, 0))),
        ids(vec![boxed(IntegerValueItem::new(None, None, None, 1))]),
        vec![ids(vec![boxed(TrueItem::new(None, None, None)), brk(3)])],
        vec![0],
    );
    graph.fix_switch_end(&mut switch);
    assert_eq!(switch.case_commands[0].len(), 1);
    let arena = ffdec_lib::graph::item_arena::current_arena().expect("unit arena");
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
    let _graph = Graph::new(None, None, Vec::new(), 0);
    let push = PushItem::new(ffdec_lib::graph::item_arena::alloc_current(boxed(
        IntegerValueItem::new(None, None, None, 41),
    )));
    let if_id = id(if_item(vec![boxed(push)], vec![]));
    let replacement = IntegerValueItem::new(None, None, None, 7);
    let replaced = Graph::process_sub_blk(if_id, Some(id(boxed(replacement))));
    assert!(replaced);
    let if_rc = ffdec_lib::graph::unit_arena::must_rc(if_id);
    let ifi = as_if(&**if_rc);
    let top_id = ifi.on_true[0];
    // Replacement (IntegerValue 7) now wraps the pushed value
    // as its base value.
    let arena = ffdec_lib::graph::item_arena::current_arena().expect("unit arena");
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
        ffdec_lib::graph::item_arena::with_item(inner_id, |item| item
            .as_any()
            .downcast_ref::<IntegerValueItem>()
            .is_some())
        .unwrap_or(false)
    );
}
