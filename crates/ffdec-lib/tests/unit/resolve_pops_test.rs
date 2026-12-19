// SPDX-License-Identifier: LGPL-3.0-or-later
//! FLEX-282 divergence-record tests for IR pop
//! resolution (lead ruling 2026-12-19: accept
//! IR=Java; see `ir::resolve_pops` module doc).

use ffdec_lib::ir::{Expr, ExprKind, Lit, Stmt};

fn lit_bool(v: bool) -> ffdec_lib::ir::ExprRef {
    Expr::new(ExprKind::Lit(Lit::Bool(v)))
}

#[test]
fn resolve_pops_assigns_pop_in_set_property_target() {
    // FLEX-282 divergence record A1 (lead ruling
    // 2026-12-19): Java assigns by identity
    // (Graph.java:1650-1654); a pop nested as a
    // set-property target resolves (the legacy Rust
    // walk dropped it, leaving §§pop()).
    use ffdec_lib::ir::ExprRef;
    fn member(base: ExprRef) -> ExprRef {
        Expr::new(ExprKind::Member {
            base: Some(base),
            display: "anchorContainer".into(),
            dot: true,
            null_cond: false,
            eval_name: None,
            ty: None,
            call_type: None,
            name: None,
            namespace: None,
        })
    }
    let mut list: Vec<Stmt> = vec![
        Stmt::Push {
            value: Some(lit_bool(true)),
            as_comment: false,
        },
        Stmt::Expr(Expr::new(ExprKind::Assign {
            target: member(Expr::new(ExprKind::Pop(None, 7))),
            value: Some(lit_bool(false)),
            compound: None,
            ty: None,
            declared_ty: None,
            init_property: false,
        })),
    ];
    ffdec_lib::ir::resolve_pops::resolve_pops_after_exit_ifs(&mut list);
    assert_eq!(list.len(), 1, "push consumed: {list:?}");
    let Stmt::Expr(e) = &list[0] else {
        panic!("assign kept: {list:?}");
    };
    let ExprKind::Assign { target, .. } = &e.kind else {
        panic!("assign form kept");
    };
    let ExprKind::Member {
        base: Some(base), ..
    } = &target.kind
    else {
        panic!("member target kept");
    };
    assert!(
        matches!(&base.kind, ExprKind::Pop(Some(resolved), 7)
            if matches!(resolved.kind, ExprKind::Lit(Lit::Bool(true)))),
        "target pop resolved to the pushed value: {base:?}"
    );
}

#[test]
fn resolve_pops_assigns_pops_in_call_receiver_and_args() {
    // A1 (call shape): receiver and argument pops
    // resolve in ascending retained order from the
    // reversed push stack (Java Graph.java:1650-1654).
    let mut list: Vec<Stmt> = vec![
        Stmt::Push {
            value: Some(lit_bool(true)),
            as_comment: false,
        },
        Stmt::Push {
            value: Some(lit_bool(false)),
            as_comment: false,
        },
        Stmt::Expr(Expr::new(ExprKind::Call {
            callee: Expr::new(ExprKind::Member {
                base: Some(Expr::new(ExprKind::Pop(None, 11))),
                display: "max".into(),
                dot: true,
                null_cond: false,
                eval_name: None,
                ty: None,
                call_type: None,
                name: None,
                namespace: None,
            }),
            args: vec![Expr::new(ExprKind::Pop(None, 12))],
            receiver: None,
        })),
    ];
    ffdec_lib::ir::resolve_pops::resolve_pops_after_exit_ifs(&mut list);
    assert_eq!(list.len(), 1, "both pushes consumed: {list:?}");
    let Stmt::Expr(e) = &list[0] else {
        panic!("call kept: {list:?}");
    };
    let ExprKind::Call { callee, args, .. } = &e.kind else {
        panic!("call form kept");
    };
    let ExprKind::Member {
        base: Some(receiver_pop),
        ..
    } = &callee.kind
    else {
        panic!("receiver member kept");
    };
    assert!(
        matches!(&receiver_pop.kind, ExprKind::Pop(Some(r), 11)
            if matches!(r.kind, ExprKind::Lit(Lit::Bool(false)))),
        "earlier pop reads the last push: {receiver_pop:?}"
    );
    assert!(
        matches!(&args[0].kind, ExprKind::Pop(Some(r), 12)
            if matches!(r.kind, ExprKind::Lit(Lit::Bool(true)))),
        "later pop reads the first push: {:?}",
        args[0]
    );
}

#[test]
fn resolve_pops_can_move_rejects_side_effecting_pushed_value() {
    // FLEX-282 divergence record A2 (lead ruling
    // 2026-12-19): Java's base hasSideEffect ORs
    // children (GraphTargetItem.java:630-644) and
    // TemporaryItem delegates to its value
    // (TemporaryItem.java:131-133), so a pushed
    // get-property-over-call value blocks the move
    // (legacy Rust trait default was plain false).
    use ffdec_lib::ir::ExprRef;
    fn call() -> ExprRef {
        Expr::new(ExprKind::Call {
            callee: Expr::new(ExprKind::Global),
            args: Vec::new(),
            receiver: None,
        })
    }
    fn getprop_over_call() -> ExprRef {
        Expr::new(ExprKind::Member {
            base: Some(call()),
            display: "x".into(),
            dot: true,
            null_cond: false,
            eval_name: None,
            ty: None,
            call_type: None,
            name: None,
            namespace: None,
        })
    }
    for pushed in [
        getprop_over_call(),
        Expr::new(ExprKind::Temp {
            index: 1,
            value: Some(getprop_over_call()),
            dup_src: false,
            dup: false,
            set: false,
            declaration: false,
        }),
    ] {
        let mut list: Vec<Stmt> = vec![
            Stmt::Push {
                value: Some(pushed),
                as_comment: false,
            },
            Stmt::Expr(Expr::new(ExprKind::Assign {
                target: Expr::new(ExprKind::Member {
                    base: Some(Expr::new(ExprKind::Pop(None, 3))),
                    display: "y".into(),
                    dot: true,
                    null_cond: false,
                    eval_name: None,
                    ty: None,
                    call_type: None,
                    name: None,
                    namespace: None,
                }),
                value: Some(lit_bool(false)),
                compound: None,
                ty: None,
                declared_ty: None,
                init_property: false,
            })),
        ];
        ffdec_lib::ir::resolve_pops::resolve_pops_after_exit_ifs(&mut list);
        assert_eq!(list.len(), 2, "push kept when it cannot move: {list:?}");
        assert!(
            matches!(&list[1], Stmt::Expr(e)
                if matches!(&e.kind, ExprKind::Assign { target, .. }
                    if matches!(&target.kind, ExprKind::Member { base: Some(b), .. }
                        if matches!(b.kind, ExprKind::Pop(None, 3))))),
            "pop stays unresolved: {list:?}"
        );
    }
}
