// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slice-5f batch C tests: `removeUnreachableCommands`,
//! `resolvePopsAfterExitIfs`, `removeUnreadSetTemporaries`,
//! and the one-loop `structureSharedConditionalTails` form,
//! over hand-built item lists.

use ffdec_lib::graph::graph::Graph;
use ffdec_lib::graph::graph_target_item::GraphTargetItem;
use ffdec_lib::graph::model::break_item::BreakItem;
use ffdec_lib::graph::model::duplicate_item::DuplicateItem;
use ffdec_lib::graph::model::false_item::FalseItem;
use ffdec_lib::graph::model::goto_item::GotoItem;
use ffdec_lib::graph::model::if_item::IfItem;
use ffdec_lib::graph::model::label_item::LabelItem;
use ffdec_lib::graph::model::loop_item::LoopItem;
use ffdec_lib::graph::model::pop_item::PopItem;
use ffdec_lib::graph::model::push_item::PushItem;
use ffdec_lib::graph::model::script_end_item::ScriptEndItem;
use ffdec_lib::graph::model::set_temporary_item::SetTemporaryItem;
use ffdec_lib::graph::model::true_item::TrueItem;
use ffdec_lib::graph::model::universal_loop_item::UniversalLoopItem;

fn true_box() -> Box<dyn GraphTargetItem> {
    Box::new(TrueItem::new(None, None, None))
}

fn false_box() -> Box<dyn GraphTargetItem> {
    Box::new(FalseItem::new(None, None, None))
}

fn label_box(name: &str) -> Box<dyn GraphTargetItem> {
    Box::new(LabelItem::new(None, None, None, name.to_string()))
}

#[test]
fn remove_unreachable_keeps_label_entries() {
    let mut list: Vec<Box<dyn GraphTargetItem>> = vec![
        true_box(),
        Box::new(BreakItem::new(None, None, None, 1)),
        false_box(),
        label_box("after"),
        true_box(),
    ];
    Graph::remove_unreachable_commands(&mut list);
    assert_eq!(list.len(), 4);
    assert!(list[2].as_any().downcast_ref::<LabelItem>().is_some());
    assert!(list[3].as_any().downcast_ref::<TrueItem>().is_some());
}

#[test]
fn resolve_pops_after_exit_if_assigns_push_values() {
    let exit_if = IfItem::new(
        None,
        None,
        None,
        true_box(),
        vec![Box::new(ScriptEndItem::new(None))],
        Vec::new(),
    );
    let mut list: Vec<Box<dyn GraphTargetItem>> = vec![
        Box::new(PushItem::new(true_box())),
        Box::new(PushItem::new(false_box())),
        Box::new(exit_if),
        Box::new(PopItem::new(None, None, None)),
    ];
    Graph::resolve_pops_after_exit_ifs(&mut list);
    assert_eq!(list.len(), 3, "push removed: {list:?}");
    let pop = list[2]
        .as_any()
        .downcast_ref::<PopItem>()
        .expect("pop kept");
    let resolved = pop.resolved_value.as_ref().expect("pop resolved");
    assert!(
        resolved.as_any().downcast_ref::<FalseItem>().is_some(),
        "single pop reads the last push (Java pops.assign reversed push order)"
    );
}

#[test]
fn remove_unread_set_temporaries_drops_unused() {
    let mut graph = Graph::new(None, None, Vec::new(), 0);
    let mut list: Vec<Box<dyn GraphTargetItem>> = vec![
        Box::new(SetTemporaryItem::new(
            None,
            None,
            None,
            true_box(),
            5,
            "",
            0,
        )),
        true_box(),
    ];
    graph.remove_unread_set_temporaries(&mut list);
    assert_eq!(list.len(), 1);
    assert!(list[0].as_any().downcast_ref::<TrueItem>().is_some());
}

#[test]
fn remove_unread_set_temporaries_keeps_read() {
    let mut graph = Graph::new(None, None, Vec::new(), 0);
    let mut list: Vec<Box<dyn GraphTargetItem>> = vec![
        Box::new(SetTemporaryItem::new(
            None,
            None,
            None,
            true_box(),
            5,
            "",
            0,
        )),
        Box::new(DuplicateItem::new(None, None, None, true_box(), 5)),
    ];
    graph.remove_unread_set_temporaries(&mut list);
    assert_eq!(list.len(), 2);
}

#[test]
fn structure_shared_tail_one_loop_form() {
    let mut graph = Graph::new(None, None, Vec::new(), 0);
    // branch.onTrue = [label "a", suffix TrueItem]
    // branch.onFalse = [gate if: onTrue=[goto "a"], onFalse=[]]
    let gate = IfItem::new(
        None,
        None,
        None,
        true_box(),
        vec![Box::new(GotoItem::new(
            None,
            None,
            None,
            Some("a".to_string()),
        ))],
        Vec::new(),
    );
    let branch = IfItem::new(
        None,
        None,
        None,
        true_box(),
        vec![label_box("a"), true_box()],
        vec![Box::new(gate)],
    );
    let mut commands: Vec<Box<dyn GraphTargetItem>> = vec![Box::new(branch)];
    let root: Vec<Box<dyn GraphTargetItem>> =
        commands.iter().map(|item| item.clone_box()).collect();
    let mut loops = Vec::new();
    graph.structure_shared_conditional_tails(&mut commands, &root, &mut loops);
    assert_eq!(loops.len(), 1, "one skip loop created");
    let universal = commands[0]
        .as_any()
        .downcast_ref::<UniversalLoopItem>()
        .expect("branch wrapped in UniversalLoopItem");
    assert_eq!(universal.loop_ref().borrow().id, 0);
    let _ = universal;
}
