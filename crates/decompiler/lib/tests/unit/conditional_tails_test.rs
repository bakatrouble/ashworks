// SPDX-License-Identifier: LGPL-3.0-or-later
//! Tests: `removeUnreachableCommands`,
//! `resolvePopsAfterExitIfs`, `removeUnreadSetTemporaries`,
//! and the one-loop `structureSharedConditionalTails` form,
//! over hand-built item lists.

use ffdec_graph::ir::final_passes::handle_set_temporary_declarations;
use ffdec_graph::ir::final_passes::remove_unreachable_commands;
use ffdec_graph::ir::final_passes::remove_unread_set_temporaries;
use ffdec_graph::ir::final_process::base_final_process;
use ffdec_graph::ir::final_process::cond_tails::structure_shared_conditional_tails;
use ffdec_graph::ir::resolve_pops::resolve_pops_after_exit_ifs;
use ffdec_graph::ir::{Dialect, Expr, ExprKind, Lit, Stmt};

fn lit_bool(v: bool) -> ffdec_graph::ir::ExprRef {
    Expr::new(ExprKind::Lit(Lit::Bool(v)))
}

#[test]
fn remove_unreachable_keeps_label_entries() {
    // the pass runs on the IR tree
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
    remove_unreachable_commands(&mut list, Dialect::As3);
    assert_eq!(list.len(), 4);
    assert!(matches!(list[2], Stmt::Label(_)));
    assert!(matches!(list[3], Stmt::Expr(_)));
}

#[test]
fn resolve_pops_after_exit_if_assigns_push_values() {
    // the pass runs on the IR tree
    // (`ir::resolve_pops::resolve_pops_after_exit_ifs`).
    let mut list: Vec<Stmt> = vec![
        Stmt::Push {
            value: Some(lit_bool(true)),
            as_comment: false,
        },
        Stmt::Push {
            value: Some(lit_bool(false)),
            as_comment: false,
        },
        Stmt::If {
            cond: lit_bool(true),
            then_: vec![Stmt::ScriptEnd("".into())],
            els: Vec::new(),
            decision_part: None,
            on_true_part: None,
            on_false_part: None,
        },
        Stmt::Pop(None, -1),
    ];
    resolve_pops_after_exit_ifs(&mut list);
    assert_eq!(list.len(), 3, "push removed: {list:?}");
    assert!(
        matches!(
            &list[2],
            Stmt::Pop(Some(resolved), _)
                if matches!(resolved.kind, ExprKind::Lit(Lit::Bool(false)))
        ),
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
    remove_unread_set_temporaries(&mut list);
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
    remove_unread_set_temporaries(&mut list);
    assert_eq!(list.len(), 2);
}

#[test]
fn structure_shared_tail_one_loop_form() {
    //  D3: the pass runs on the IR tree
    // (`ir::final_process::cond_tails::structure_shared_conditional_tails`).
    // branch.then_ = [label "a", true]
    // branch.els = [gate if: then_=[goto "a"], els=[]]
    let gate = Stmt::If {
        cond: lit_bool(true),
        then_: vec![Stmt::Goto {
            label: Some("a".into()),
            body: None,
        }],
        els: Vec::new(),
        decision_part: None,
        on_true_part: None,
        on_false_part: None,
    };
    let branch = Stmt::If {
        cond: lit_bool(true),
        then_: vec![Stmt::Label("a".into()), Stmt::Expr(lit_bool(true))],
        els: vec![gate],
        decision_part: None,
        on_true_part: None,
        on_false_part: None,
    };
    let mut commands: Vec<Stmt> = vec![branch];
    let root: Vec<Stmt> = commands.clone();
    structure_shared_conditional_tails(&mut commands, &root, Dialect::As3);
    let universal_loop_id = match &commands[0] {
        Stmt::UniversalLoop { loop_id, .. } => *loop_id,
        other => panic!("branch wrapped in UniversalLoop, got {other:?}"),
    };
    assert_eq!(universal_loop_id, 0);
}

#[test]
fn structure_shared_tail_nested_form() {
    // branch.then_ = [true, label "a", false]
    // branch.els = [goto "a"]
    // Expected: ULoop0 { ULoop1 { branch(then_=[true], els=[break1]),
    // break1 }, false, break0 }.
    let branch = Stmt::If {
        cond: lit_bool(true),
        then_: vec![
            Stmt::Expr(lit_bool(true)),
            Stmt::Label("a".into()),
            Stmt::Expr(lit_bool(false)),
        ],
        els: vec![Stmt::Goto {
            label: Some("a".into()),
            body: None,
        }],
        decision_part: None,
        on_true_part: None,
        on_false_part: None,
    };
    let mut commands: Vec<Stmt> = vec![branch];
    let root: Vec<Stmt> = commands.clone();
    structure_shared_conditional_tails(&mut commands, &root, Dialect::As3);
    let Stmt::UniversalLoop {
        body: outer,
        loop_id: outer_id,
        ..
    } = &commands[0]
    else {
        panic!(
            "branch wrapped in outer UniversalLoop, got {:?}",
            commands[0]
        );
    };
    assert_eq!(*outer_id, 0);
    assert_eq!(outer.len(), 3, "join loop, suffix, skip break: {outer:?}");
    let Stmt::UniversalLoop {
        body: inner,
        loop_id: inner_id,
        ..
    } = &outer[0]
    else {
        panic!("join loop first, got {:?}", outer[0]);
    };
    assert_eq!(*inner_id, 1);
    assert!(matches!(&inner[0], Stmt::If { .. }), "branch clone first");
    assert!(
        matches!(&inner[1], Stmt::Break { loop_id: 1, .. }),
        "join break second: {:?}",
        inner[1]
    );
    assert!(matches!(&outer[1], Stmt::Expr(_)), "suffix preserved");
    assert!(
        matches!(&outer[2], Stmt::Break { loop_id: 0, .. }),
        "skip break last: {:?}",
        outer[2]
    );
    // The goto in the branch clone became a break to the join loop.
    let Stmt::If { els, .. } = &inner[0] else {
        panic!("branch clone is an if");
    };
    assert!(
        matches!(els.as_slice(), [Stmt::Break { loop_id: 1, .. }]),
        "tail jump replaced by join break: {els:?}"
    );
}

#[test]
fn base_final_process_flattens_true_if() {
    let mut list: Vec<Stmt> = vec![
        Stmt::If {
            cond: lit_bool(true),
            then_: vec![Stmt::Expr(lit_bool(true))],
            els: vec![Stmt::Expr(lit_bool(false))],
            decision_part: None,
            on_true_part: None,
            on_false_part: None,
        },
        Stmt::Expr(lit_bool(false)),
    ];
    base_final_process(&mut list);
    assert_eq!(list.len(), 2);
    assert!(matches!(&list[0], Stmt::Expr(e) if matches!(e.kind, ExprKind::Lit(Lit::Bool(true)))));
    assert!(matches!(&list[1], Stmt::Expr(e) if matches!(e.kind, ExprKind::Lit(Lit::Bool(false)))));
}

#[test]
fn base_final_process_recognizes_for_from_while() {
    // init item and while on line 7; trailing body item on line 7
    // becomes the step. cond list [init-expr, test] -> for init
    // [prev, init-expr], cond test.
    let init_expr = Expr::at(ExprKind::Lit(Lit::Int(0, "0".into(), false)), 7);
    let test_expr = Expr::at(
        ExprKind::Binary {
            op: ffdec_graph::ir::BinOp::Lt,
            left: Expr::new(ExprKind::Local {
                reg: 1,
                computed: None,
                ty: None,
                declared_ty: None,
            }),
            right: Expr::new(ExprKind::Lit(Lit::Int(10, "10".into(), false))),
            coerce_left: None,
            coerce_right: None,
        },
        7,
    );
    let step_stmt = Stmt::Expr(Expr::at(
        ExprKind::Unary {
            op: ffdec_graph::ir::UnOp::PostInc,
            operand: Expr::new(ExprKind::Local {
                reg: 1,
                computed: None,
                ty: None,
                declared_ty: None,
            }),
            ty: None,
        },
        7,
    ));
    let mut list: Vec<Stmt> = vec![
        Stmt::Expr(Expr::at(ExprKind::Lit(Lit::Int(0, "0".into(), false)), 7)),
        Stmt::While {
            cond: vec![init_expr, test_expr],
            body: vec![
                Stmt::Expr(Expr::at(ExprKind::Lit(Lit::Int(1, "1".into(), false)), 8)),
                step_stmt,
            ],
            label: None,
            line: 7,
            loop_id: 3,
        },
    ];
    base_final_process(&mut list);
    assert_eq!(list.len(), 1, "prev item moved into for init: {list:?}");
    let Stmt::For {
        init,
        step,
        body,
        loop_id,
        ..
    } = &list[0]
    else {
        panic!("while converted to for, got {:?}", list[0]);
    };
    assert_eq!(init.len(), 2, "prev + cond init expr: {init:?}");
    assert_eq!(step.len(), 1, "trailing same-line body item: {step:?}");
    assert_eq!(body.len(), 1, "remaining body: {body:?}");
    assert_eq!(*loop_id, 3);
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
            decision_part: None,
            on_true_part: None,
            on_false_part: None,
        },
        Stmt::Expr(lit_bool(false)),
    ];
    remove_unreachable_commands(&mut list, Dialect::As3);
    assert_eq!(list.len(), 1);
}

#[test]
fn handle_set_temporary_declarations_marks_top_level() {
    let mut list: Vec<Stmt> = vec![Stmt::TempAssign {
        index: 5,
        value: Some(lit_bool(true)),
    }];
    handle_set_temporary_declarations(&mut list, Dialect::As3);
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
        decision_part: None,
        on_true_part: None,
        on_false_part: None,
    }];
    handle_set_temporary_declarations(&mut list, Dialect::As3);
    assert_eq!(list.len(), 2);
    assert!(matches!(
        &list[0],
        Stmt::TempDecl { index: 7, value, .. }
            if matches!(value.kind, ExprKind::Empty)
    ));
}
