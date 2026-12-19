// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slice-5f batch C tests: `removeUnreachableCommands`,
//! `resolvePopsAfterExitIfs`, `removeUnreadSetTemporaries`,
//! and the one-loop `structureSharedConditionalTails` form,
//! over hand-built item lists.

use ffdec_lib::graph::graph::Graph;
use ffdec_lib::graph::graph_target_item::GraphTargetItem;
use ffdec_lib::graph::model::false_item::FalseItem;
use ffdec_lib::graph::model::goto_item::GotoItem;
use ffdec_lib::graph::model::if_item::IfItem;
use ffdec_lib::graph::model::label_item::LabelItem;
use ffdec_lib::graph::model::loop_item::LoopItem;
use ffdec_lib::graph::model::pop_item::PopItem;
use ffdec_lib::graph::model::push_item::PushItem;
use ffdec_lib::graph::model::script_end_item::ScriptEndItem;
use ffdec_lib::graph::model::true_item::TrueItem;
use ffdec_lib::graph::model::universal_loop_item::UniversalLoopItem;
use ffdec_lib::ir::{Dialect, Expr, ExprKind, Lit, Stmt};

fn true_box() -> Box<dyn GraphTargetItem> {
    Box::new(TrueItem::new(None, None, None))
}

fn false_box() -> Box<dyn GraphTargetItem> {
    Box::new(FalseItem::new(None, None, None))
}

fn label_box(name: &str) -> Box<dyn GraphTargetItem> {
    Box::new(LabelItem::new(None, None, None, name.to_string()))
}

fn lit_bool(v: bool) -> ffdec_lib::ir::ExprRef {
    Expr::new(ExprKind::Lit(Lit::Bool(v)))
}

#[test]
fn remove_unreachable_keeps_label_entries() {
    // FLEX-282: the pass runs on the IR tree
    // (`ir::final_passes::remove_unreachable_commands`).
    let mut list: Vec<Stmt> = vec![
        Stmt::Expr(lit_bool(true)),
        Stmt::Break {
            label: None,
            script_end_return: false,
            loop_id: 0,
        },
        Stmt::Expr(lit_bool(false)),
        Stmt::Label("after".into()),
        Stmt::Expr(lit_bool(true)),
    ];
    ffdec_lib::ir::final_passes::remove_unreachable_commands(&mut list, Dialect::As3);
    assert_eq!(list.len(), 4);
    assert!(matches!(list[2], Stmt::Label(_)));
    assert!(matches!(list[3], Stmt::Expr(_)));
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
    let mut list: Vec<Stmt> = vec![
        Stmt::TempAssign {
            index: 5,
            value: Some(lit_bool(true)),
        },
        Stmt::Expr(lit_bool(true)),
    ];
    ffdec_lib::ir::final_passes::remove_unread_set_temporaries(&mut list);
    assert_eq!(list.len(), 1);
    assert!(matches!(list[0], Stmt::Expr(_)));
}

#[test]
fn remove_unread_set_temporaries_keeps_read() {
    let mut list: Vec<Stmt> = vec![
        Stmt::TempAssign {
            index: 5,
            value: Some(lit_bool(true)),
        },
        Stmt::Expr(Expr::new(ExprKind::Temp {
            index: 5,
            value: Some(lit_bool(true)),
            dup_src: false,
            dup: true,
            set: false,
            declaration: false,
        })),
    ];
    ffdec_lib::ir::final_passes::remove_unread_set_temporaries(&mut list);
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

#[test]
fn remove_unreachable_if_both_branches_transfer() {
    let brk = || Stmt::Break {
        label: None,
        script_end_return: false,
        loop_id: 0,
    };
    let mut list: Vec<Stmt> = vec![
        Stmt::If {
            cond: lit_bool(true),
            then_: vec![brk()],
            els: vec![brk()],
        },
        Stmt::Expr(lit_bool(false)),
    ];
    ffdec_lib::ir::final_passes::remove_unreachable_commands(&mut list, Dialect::As3);
    assert_eq!(list.len(), 1);
}

#[test]
fn handle_set_temporary_declarations_marks_top_level() {
    let mut list: Vec<Stmt> = vec![Stmt::TempAssign {
        index: 5,
        value: Some(lit_bool(true)),
    }];
    ffdec_lib::ir::final_passes::handle_set_temporary_declarations(&mut list, Dialect::As3);
    assert!(matches!(
        &list[0],
        Stmt::TempDecl { index: 5, header, .. } if header.as_ref() == "var _temp_5:* = "
    ));
}

#[test]
fn handle_set_temporary_declarations_inserts_for_nested() {
    // A nested set-temporary inside an if condition
    // converts to a counted opaque capture.
    let nested = Expr::new(ExprKind::Opaque {
        name: "SetTemporaryItem".into(),
        rendered: "_temp_7 = true".into(),
        prec: 0,
    });
    let mut list: Vec<Stmt> = vec![Stmt::If {
        cond: nested,
        then_: vec![Stmt::Expr(lit_bool(true))],
        els: Vec::new(),
    }];
    ffdec_lib::ir::final_passes::handle_set_temporary_declarations(&mut list, Dialect::As3);
    assert_eq!(list.len(), 2);
    assert!(matches!(
        &list[0],
        Stmt::TempDecl { index: 7, value, .. }
            if matches!(value.kind, ExprKind::Empty)
    ));
}
