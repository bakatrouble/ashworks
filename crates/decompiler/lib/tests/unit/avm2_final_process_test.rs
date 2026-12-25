// SPDX-License-Identifier: LGPL-3.0-or-later
//!  D3 tests: `AVM2Graph.finalProcess` segments
//! on the IR (enumeration re-check, switch merge,
//! level-0 trims, HasNext-if conversion, setlocal fold
//! into return), driven through
//! `ir::final_process::avm2::final_process_all_avm2`.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use ffdec_avm2::abc::avm2::avm2_code::Avm2Code;
use ffdec_graph::final_process_local_data::FinalProcessLocalData;
use ffdec_graph::ir::final_process::avm2::{Avm2FinalCtx, final_process_all_avm2};
use ffdec_graph::ir::{Expr, ExprKind, ExprRef, Lit, Stmt, SwitchCase};

use crate::avm2_property_fixture::make_abc;

fn local(reg: i32) -> ExprRef {
    Expr::new(ExprKind::Local {
        reg,
        computed: None,
        ty: None,
        declared_ty: None,
    })
}

fn run(list: &mut Vec<Stmt>) {
    let mut data = FinalProcessLocalData::new(Vec::new());
    let addrs: HashMap<usize, i32> = HashMap::new();
    let mut ctx = Avm2FinalCtx {
        data: &mut data,
        code: Rc::new(RefCell::new(Avm2Code::new())),
        abc: Rc::new(make_abc()),
        expr_addrs: &addrs,
    };
    final_process_all_avm2(list, &mut ctx);
}

fn enumeration_while() -> Stmt {
    Stmt::While {
        cond: vec![Expr::new(ExprKind::HasNext {
            obj: Some(local(1)),
            index: Some(local(0)),
        })],
        body: vec![Stmt::Expr(Expr::new(ExprKind::AssignLocal {
            reg: 2,
            value: Some(Expr::new(ExprKind::Next {
                value: true,
                index: local(0),
                obj: local(1),
                local_reg: None,
            })),
            compound_op: None,
            compound_value: None,
            ty: None,
            hide_value: false,
            declared_ty: None,
        }))],
        label: None,
        line: 0,
        loop_id: 1,
    }
}

#[test]
fn final_process_enumeration_recheck() {
    let mut list: Vec<Stmt> = vec![enumeration_while()];
    run(&mut list);
    assert_eq!(list.len(), 1);
    assert!(
        matches!(&list[0], Stmt::ForIn { each: true, .. }),
        "while recognized as for-each-in during finalProcess: {:?}",
        list[0]
    );
}

#[test]
fn final_process_enumeration_recheck_temp_first() {
    // Dup-temp shape: body starts with a temp decl of the next
    // value, then the loop variable assignment of the same next.
    let next = || {
        Expr::new(ExprKind::Next {
            value: true,
            index: local(0),
            obj: local(1),
            local_reg: None,
        })
    };
    let mut list: Vec<Stmt> = vec![Stmt::While {
        cond: vec![Expr::new(ExprKind::HasNext {
            obj: Some(local(1)),
            index: Some(local(0)),
        })],
        body: vec![
            Stmt::TempDecl {
                index: 4,
                header: Rc::from("var _temp_4:* = "),
                value: next(),
            },
            Stmt::Expr(Expr::new(ExprKind::AssignLocal {
                reg: 2,
                value: Some(next()),
                compound_op: None,
                compound_value: None,
                ty: None,
                hide_value: false,
                declared_ty: None,
            })),
            Stmt::Expr(local(2)),
        ],
        label: None,
        line: 0,
        loop_id: 1,
    }];
    run(&mut list);
    let Stmt::ForIn {
        each, expr, body, ..
    } = &list[0]
    else {
        panic!("temp-first while converted to for-each-in: {:?}", list[0]);
    };
    assert!(*each, "nextvalue converts to for-each-in");
    let ExprKind::Binary { left, right, .. } = &expr.kind else {
        panic!("for-in expression kept: {expr:?}");
    };
    assert!(
        matches!(&left.kind, ExprKind::Local { reg: 2, .. }),
        "loop variable is the assigned register: {left:?}"
    );
    assert!(
        matches!(&right.kind, ExprKind::Local { reg: 1, .. }),
        "collection is the hasnext object: {right:?}"
    );
    assert_eq!(body.len(), 1, "both next assignments dropped: {body:?}");
}

#[test]
fn final_process_level0_returnvoid_trim() {
    let mut list: Vec<Stmt> = vec![Stmt::Expr(local(1)), Stmt::Return(None)];
    run(&mut list);
    assert!(
        list.iter().all(|item| !matches!(item, Stmt::Return(None))),
        "trailing returnvoid trimmed at level 0: {list:?}"
    );
}

#[test]
fn final_process_has_next_if_conversion() {
    let if_stmt = Stmt::If {
        cond: Expr::new(ExprKind::HasNext {
            obj: Some(local(1)),
            index: Some(local(0)),
        }),
        then_: vec![Stmt::Expr(Expr::new(ExprKind::AssignLocal {
            reg: 2,
            value: Some(Expr::new(ExprKind::Next {
                value: true,
                index: local(0),
                obj: local(1),
                local_reg: None,
            })),
            compound_op: None,
            compound_value: None,
            ty: None,
            hide_value: false,
            declared_ty: None,
        }))],
        els: vec![Stmt::Expr(local(9))],
        decision_part: None,
        on_true_part: None,
        on_false_part: None,
    };
    let mut list: Vec<Stmt> = vec![if_stmt];
    run(&mut list);
    assert!(
        list.iter()
            .any(|item| matches!(item, Stmt::ForIn { each: true, .. })),
        "hasNext-if converted to for-each-in: {list:?}"
    );
    assert!(
        list.iter().any(|item| matches!(item, Stmt::Expr(e) if matches!(&e.kind, ExprKind::Local { reg: 9, .. }))),
        "on-false body spliced after the loop: {list:?}"
    );
}

#[test]
fn final_process_setlocal_fold_into_return() {
    let mut list: Vec<Stmt> = vec![
        Stmt::Expr(Expr::new(ExprKind::AssignLocal {
            reg: 2,
            value: Some(local(0)),
            compound_op: None,
            compound_value: None,
            ty: None,
            hide_value: false,
            declared_ty: None,
        })),
        Stmt::Return(Some(local(2))),
    ];
    run(&mut list);
    assert_eq!(list.len(), 1, "setlocal folded away: {list:?}");
    let value_reg = match &list[0] {
        Stmt::Return(Some(value)) => match &value.kind {
            ExprKind::Local { reg, .. } => Some(*reg),
            _ => None,
        },
        _ => None,
    };
    assert_eq!(
        value_reg,
        Some(0),
        "return value replaced by setlocal value"
    );
}

fn int_expr(value: i32) -> ExprRef {
    Expr::new(ExprKind::Lit(Lit::Int(
        value,
        Rc::from(value.to_string().as_str()),
        false,
    )))
}

fn stub_body(pushed: i32, loop_id: i64) -> Vec<Stmt> {
    vec![
        Stmt::Push {
            value: Some(int_expr(pushed)),
            as_comment: false,
        },
        Stmt::Break {
            label: None,
            script_end_return: false,
            loop_id,
        },
    ]
}

#[test]
fn final_process_switch_merge() {
    let prev = Stmt::Switch {
        scrutinee: local(0),
        cases: vec![
            SwitchCase {
                values: vec![int_expr(11)],
                body: stub_body(1, 7),
            },
            SwitchCase {
                values: vec![Expr::new(ExprKind::Default)],
                body: stub_body(2, 7),
            },
        ],
        label: None,
        loop_id: 7,
        additional_default_position: -1,
        additional_default_values: Vec::new(),
    };
    let this = Stmt::Switch {
        scrutinee: Expr::new(ExprKind::Pop(None, -1)),
        cases: vec![
            SwitchCase {
                values: vec![int_expr(1)],
                body: vec![Stmt::Expr(local(5))],
            },
            SwitchCase {
                values: vec![Expr::new(ExprKind::Default)],
                body: vec![Stmt::Expr(local(6))],
            },
        ],
        label: None,
        loop_id: 8,
        additional_default_position: -1,
        additional_default_values: Vec::new(),
    };
    let mut list: Vec<Stmt> = vec![prev, this];
    run(&mut list);
    let switches: Vec<&Stmt> = list
        .iter()
        .filter(|item| matches!(item, Stmt::Switch { .. }))
        .collect();
    assert_eq!(
        switches.len(),
        1,
        "adjacent switches merged into one: {list:?}"
    );
    let merged_value = match &switches[0] {
        Stmt::Switch { cases, .. } => {
            cases
                .first()
                .and_then(|c| c.values.first())
                .map(|v| match &v.kind {
                    ExprKind::Lit(Lit::Int(n, _, _)) => *n,
                    _ => -1,
                })
        }
        _ => None,
    };
    assert_eq!(
        merged_value,
        Some(11),
        "case value replaced by the prev switch expression"
    );
}

#[test]
fn final_process_has_next_if_with_dup_temp_converts_to_for_in() {
    // `for (x in o) return x;` compiles to an `if (hasnext)`
    // whose body opens with the dup'd temp of the nextname
    // result followed by the loop variable assignment.
    let next = || {
        Expr::new(ExprKind::Next {
            value: false,
            index: local(0),
            obj: local(1),
            local_reg: None,
        })
    };
    let mut list: Vec<Stmt> = vec![Stmt::If {
        cond: Expr::new(ExprKind::HasNext {
            obj: Some(local(1)),
            index: Some(local(0)),
        }),
        then_: vec![
            Stmt::TempAssign {
                index: 2,
                value: Some(next()),
            },
            Stmt::Expr(Expr::new(ExprKind::AssignLocal {
                reg: 5,
                value: Some(next()),
                compound_op: None,
                compound_value: None,
                ty: None,
                hide_value: false,
                declared_ty: None,
            })),
            Stmt::Return(Some(local(5))),
        ],
        els: vec![],
        decision_part: None,
        on_true_part: None,
        on_false_part: None,
    }];
    run(&mut list);
    let Stmt::ForIn {
        each, expr, body, ..
    } = &list[0]
    else {
        panic!("temp-first hasnext-if converted to for-in: {:?}", list[0]);
    };
    assert!(!*each, "nextname converts to for-in");
    let ExprKind::Binary { left, .. } = &expr.kind else {
        panic!("for-in expression kept: {expr:?}");
    };
    assert!(
        matches!(&left.kind, ExprKind::Local { reg: 5, .. }),
        "loop variable is the assigned register: {left:?}"
    );
    assert_eq!(body.len(), 1, "both next assignments dropped: {body:?}");
}
