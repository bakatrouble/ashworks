// SPDX-License-Identifier: LGPL-3.0-or-later
//! Tests: `finalProcess` constant-branch
//! flattening, `expandGotos`, `processScriptEnd`,
//! `processIfGotos` merging, `propagateBreaks` switch
//! retargeting, `restructureWhileTrueContinueOuter`,
//! `removeTrailingContinues`, and `mergeDuplicatedConditionals`,
//! over hand-built item lists (no SWF needed).

use ffdec_lib::graph::graph::GraphContext;
use ffdec_lib::graph::graph::eliminate_breaks::remove_trailing_continues;
use ffdec_lib::graph::graph::new_graph_context;
use ffdec_lib::graph::graph::restructure_while::restructure_while_true_continue_outer;
use ffdec_lib::graph::graph::script_end::process_script_end;
use ffdec_lib::graph::graph_target_item::GraphTargetItem;
use ffdec_lib::graph::item_arena::ItemId;
use ffdec_lib::graph::item_arena::current_arena;
use ffdec_lib::graph::item_arena::id_from_box;
use ffdec_lib::graph::item_arena::ids_from_boxes;
use ffdec_lib::graph::item_arena::open_unit;
use ffdec_lib::graph::loop_::Loop;
use ffdec_lib::graph::model::continue_item::ContinueItem;
use ffdec_lib::graph::model::false_item::FalseItem;
use ffdec_lib::graph::model::if_item::IfItem;
use ffdec_lib::graph::model::true_item::TrueItem;
use ffdec_lib::graph::model::while_item::WhileItem;
use ffdec_lib::graph::unit_arena::must_rc;
use ffdec_lib::ir::final_process::base_final_process_all;
use ffdec_lib::ir::goto_expand::expand_gotos;
use ffdec_lib::ir::goto_ifs::process_if_gotos;
use ffdec_lib::ir::merge_conditionals::merge_duplicated_conditionals;
use ffdec_lib::ir::propagate_breaks::propagate_breaks;

fn graph() -> GraphContext {
    new_graph_context(None, None, Vec::new(), 0)
}

fn true_box() -> Box<dyn GraphTargetItem> {
    Box::new(TrueItem::new(None, None, None))
}

fn false_box() -> Box<dyn GraphTargetItem> {
    Box::new(FalseItem::new(None, None, None))
}

#[test]
fn final_process_flattens_if_true() {
    // base finalProcess runs on the IR.
    use ffdec_lib::ir::{Dialect, Expr, ExprKind, Lit, Stmt};
    let stmt_lit = |b: bool| Stmt::Expr(Expr::new(ExprKind::Lit(Lit::Bool(b))));
    let mut list: Vec<Stmt> = vec![
        Stmt::If {
            cond: Expr::new(ExprKind::Lit(Lit::Bool(true))),
            then_: vec![stmt_lit(true)],
            els: vec![stmt_lit(false)],
            decision_part: None,
            on_true_part: None,
            on_false_part: None,
        },
        stmt_lit(false),
    ];
    base_final_process_all(&mut list, Dialect::As3);
    assert_eq!(list.len(), 2);
    assert!(matches!(
        &list[0],
        Stmt::Expr(e) if matches!(e.kind, ExprKind::Lit(Lit::Bool(true)))
    ));
    assert!(matches!(
        &list[1],
        Stmt::Expr(e) if matches!(e.kind, ExprKind::Lit(Lit::Bool(false)))
    ));
}

#[test]
fn expand_gotos_appends_label_and_targets() {
    //  step 6a: the pass runs on the IR tree
    // (`ir::goto_expand::expand_gotos`).
    use ffdec_lib::ir::{Expr, ExprKind, Lit, Stmt};
    let mut list: Vec<Stmt> = vec![
        Stmt::Expr(Expr::new(ExprKind::Lit(Lit::Bool(true)))),
        Stmt::Goto {
            label: Some("addr1".into()),
            body: Some(vec![Stmt::Expr(Expr::new(ExprKind::Lit(Lit::Bool(false))))]),
        },
    ];
    expand_gotos(&mut list);
    assert_eq!(list.len(), 3);
    assert!(matches!(
        &list[1],
        Stmt::Label(name) if &**name == "addr1"
    ));
    assert!(matches!(
        &list[2],
        Stmt::Expr(e) if matches!(e.kind, ExprKind::Lit(Lit::Bool(false)))
    ));
}

#[test]
fn process_script_end_strips_trailing() {
    //  step 6b-fix: processScriptEnd stays
    // legacy in translate (see graph/graph/script_end.rs).
    // Step-7 flip: runs on the IR tree in translate.
    let mut list: Vec<ffdec_lib::ir::Stmt> = vec![
        ffdec_lib::ir::Stmt::Expr(ffdec_lib::ir::Expr::new(ffdec_lib::ir::ExprKind::Lit(
            ffdec_lib::ir::Lit::Bool(true),
        ))),
        ffdec_lib::ir::Stmt::ScriptEnd("return;".into()),
        ffdec_lib::ir::Stmt::ScriptEnd("return;".into()),
    ];
    process_script_end(&mut list);
    assert_eq!(list.len(), 1);
    assert!(
        matches!(&list[0], ffdec_lib::ir::Stmt::Expr(e) if matches!(e.kind, ffdec_lib::ir::ExprKind::Lit(ffdec_lib::ir::Lit::Bool(true))))
    );
}

#[test]
fn process_if_gotos_merges_branch_gotos() {
    //  step 6c: the pass runs on the IR tree
    // (`ir::goto_ifs::process_if_gotos`).
    use ffdec_lib::ir::{Expr, ExprKind, Lit, Stmt};
    let goto = |label: &str| Stmt::Goto {
        label: Some(label.into()),
        body: None,
    };
    let mut list: Vec<Stmt> = vec![
        Stmt::If {
            cond: Expr::new(ExprKind::Lit(Lit::Bool(true))),
            then_: vec![goto("a")],
            els: vec![goto("a")],
            decision_part: None,
            on_true_part: None,
            on_false_part: None,
        },
        Stmt::Expr(Expr::new(ExprKind::Lit(Lit::Bool(true)))),
    ];
    let mut all_gotos: Vec<Option<String>> = vec![Some("a".to_string())];
    process_if_gotos(&mut all_gotos, &mut list);
    // Java phase 1 drops items after the if; phase 2 inserts
    // the merged goto right after it.
    assert_eq!(list.len(), 2);
    let Stmt::If { then_, els, .. } = &list[0] else {
        panic!("if kept");
    };
    assert!(then_.is_empty() && els.is_empty());
    assert!(matches!(
        &list[1],
        Stmt::Goto { label: Some(name), .. } if &**name == "a"
    ));
    assert!(all_gotos.is_empty(), "merged label removed from records");
}

#[test]
fn propagate_breaks_retargets_inner_switch_breaks() {
    //  step 5a: the pass runs on the IR tree
    // (`ir::propagate_breaks::propagate_breaks`).
    use ffdec_lib::ir::{Expr, ExprKind, Lit, Stmt, SwitchCase};
    fn has_outer_break(stmt: &Stmt) -> bool {
        if matches!(stmt, Stmt::Break { loop_id: 7, .. }) {
            return true;
        }
        stmt.subs()
            .iter()
            .any(|sub| sub.iter().any(has_outer_break))
    }
    let scr = Expr::new(ExprKind::Lit(Lit::Bool(true)));
    let inner = Stmt::Switch {
        scrutinee: scr.clone(),
        cases: vec![SwitchCase {
            values: vec![scr.clone()],
            body: vec![Stmt::Break {
                label: None,
                script_end_return: false,
                loop_id: 7,
            }],
        }],
        label: None,
        loop_id: 9,
        additional_default_position: -1,
        additional_default_values: Vec::new(),
    };
    let outer = Stmt::Switch {
        scrutinee: scr.clone(),
        cases: vec![SwitchCase {
            values: vec![scr],
            body: vec![inner],
        }],
        label: None,
        loop_id: 7,
        additional_default_position: -1,
        additional_default_values: Vec::new(),
    };
    let mut list: Vec<Stmt> = vec![outer];
    propagate_breaks(&mut list);
    let Stmt::Switch { cases, .. } = &list[0] else {
        panic!("outer switch kept");
    };
    let Stmt::Switch {
        cases: inner_cases, ..
    } = &cases[0].body[0]
    else {
        panic!("inner switch kept");
    };
    // The retargeted break (now loop 9) is then popped by
    // fixSwitchEnd ("remove last break from last section");
    // no break targeting the outer loop (7) remains.
    assert!(
        !list.iter().any(has_outer_break),
        "outer-loop breaks retargeted to the inner switch"
    );
    assert!(inner_cases[0].body.is_empty());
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

#[test]
fn restructure_while_true_outer_continue() {
    let mut graph = graph();
    let loop_ref = Loop::new(1, None, None);
    let ifi = IfItem::new(
        None,
        None,
        None,
        id(true_box()),
        ids(vec![Box::new(ContinueItem::new(None, None, None, 2))]),
        Vec::new(),
    );
    let whi = WhileItem::new(
        None,
        None,
        None,
        loop_ref,
        Some(ids(vec![true_box()])),
        Some(ids(vec![Box::new(ifi)])),
    );
    let mut list = ids(vec![Box::new(whi), false_box()]);
    restructure_while_true_continue_outer(&mut graph, &mut list);
    assert_eq!(list.len(), 1, "trailing statements dropped (no breaks)");
    let list0_rc = must_rc(list[0]);
    let whi = list0_rc
        .as_any()
        .downcast_ref::<WhileItem>()
        .expect("while kept");
    let expr = whi.expression.as_ref().expect("expression");
    assert_eq!(expr.len(), 1);
    let arena = current_arena().expect("unit arena");
    assert!(
        arena
            .borrow()
            .get(expr[0])
            .as_any()
            .downcast_ref::<FalseItem>()
            .is_some(),
        "condition inverted: TrueItem.invert() is FalseItem (Java)"
    );
    assert!(
        whi.commands.as_ref().is_none_or(Vec::is_empty),
        "if removed from body"
    );
}

#[test]
fn remove_trailing_continues_strips_body_end() {
    let loop_ref = Loop::new(3, None, None);
    let whi = WhileItem::new(
        None,
        None,
        None,
        loop_ref,
        Some(ids(vec![true_box()])),
        Some(ids(vec![
            true_box(),
            Box::new(ContinueItem::new(None, None, None, 3)),
        ])),
    );
    let mut list = ids(vec![Box::new(whi)]);
    remove_trailing_continues(&mut list);
    let list0_rc = must_rc(list[0]);
    let whi = list0_rc
        .as_any()
        .downcast_ref::<WhileItem>()
        .expect("while kept");
    let commands = whi.commands.as_ref().expect("commands");
    assert_eq!(commands.len(), 1);
    let arena = current_arena().expect("unit arena");
    assert!(
        arena
            .borrow()
            .get(commands[0])
            .as_any()
            .downcast_ref::<TrueItem>()
            .is_some()
    );
}

#[test]
fn merge_duplicated_conditionals_merges() {
    //  step 5c: the pass runs on the IR tree
    // (`ir::merge_conditionals::merge_duplicated_conditionals`).
    use ffdec_lib::ir::{Expr, ExprKind, Lit, Stmt, UnOp};
    fn lit(v: bool) -> ffdec_lib::ir::ExprRef {
        Expr::new(ExprKind::Lit(Lit::Bool(v)))
    }
    fn temp(
        index: i32,
        dup: bool,
        dup_src: bool,
        value: ffdec_lib::ir::ExprRef,
    ) -> ffdec_lib::ir::ExprRef {
        Expr::new(ExprKind::Temp {
            index,
            value: Some(value),
            dup_src,
            dup,
            set: false,
            declaration: false,
        })
    }
    let saved = Stmt::TempAssign {
        index: 5,
        value: Some(lit(true)),
    };
    let push = Stmt::Push {
        value: Some(temp(5, false, true, lit(true))),
        as_comment: false,
    };
    let first = Stmt::If {
        cond: temp(5, true, false, lit(true)),
        then_: vec![Stmt::Expr(lit(true))],
        els: Vec::new(),
        decision_part: None,
        on_true_part: None,
        on_false_part: None,
    };
    let second = Stmt::If {
        cond: Expr::new(ExprKind::Unary {
            op: UnOp::Not,
            operand: Expr::new(ExprKind::Pop(None, 0)),
            ty: None,
        }),
        then_: vec![Stmt::Expr(lit(false))],
        els: Vec::new(),
        decision_part: None,
        on_true_part: None,
        on_false_part: None,
    };
    let mut list: Vec<Stmt> = vec![saved, push, first, second];
    let root = list.clone();
    merge_duplicated_conditionals(&mut list, &root);
    // SetTemporary + Push + second If removed; first If now
    // carries the second's then branch as its else branch.
    assert_eq!(list.len(), 1);
    let Stmt::If {
        cond, then_, els, ..
    } = &list[0]
    else {
        panic!("merged if kept");
    };
    assert_eq!(then_.len(), 1);
    assert_eq!(els.len(), 1);
    assert!(matches!(
        &els[0],
        Stmt::Expr(e) if matches!(e.kind, ExprKind::Lit(Lit::Bool(false)))
    ));
    assert!(
        matches!(cond.kind, ExprKind::Lit(Lit::Bool(true))),
        "expression replaced by saved value"
    );
}
