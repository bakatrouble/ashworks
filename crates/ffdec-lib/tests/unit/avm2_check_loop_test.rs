// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slice-6e-3h tests: `AVM2Graph.checkLoop`
//! enumeration recognition via the `check_loop_item`
//! hook dispatch.
//!
//! Step-7 flip seam (design doc seam 1): print-time
//! enumeration recognition is a no-op in the hook;
//! the IR final-process enumeration re-check owns
//! the recognition. These tests pin the seam
//! behavior (loop statement passes through).

use std::cell::RefCell;
use std::rc::Rc;

use ffdec_lib::flash::abc::avm2::avm2_code::Avm2Code;
use ffdec_lib::flash::abc::avm2::graph::avm2_graph::Avm2Graph;
use ffdec_lib::flash::abc::avm2_local_data::Avm2LocalData;
use ffdec_lib::graph::graph::Graph;
use ffdec_lib::graph::translate_stack::TranslateStack;
use ffdec_lib::ir::print_arena::stmt_list_from;
use ffdec_lib::ir::{Expr, ExprKind, Stmt};

use crate::avm2_property_fixture::make_abc;

fn local_expr(reg: i32) -> ffdec_lib::ir::ExprRef {
    Expr::new(ExprKind::Local {
        reg,
        computed: None,
        ty: None,
        declared_ty: None,
    })
}

fn enumeration_while(next_obj_reg: i32) -> Stmt {
    // while (hasNext(obj=reg0, index=reg1)) {
    //     reg2 = nextvalue(obj=regN, index=reg1); }
    let hn = Expr::new(ExprKind::HasNext {
        obj: Some(local_expr(0)),
        index: Some(local_expr(1)),
    });
    let next = local_expr(next_obj_reg);
    let set_local = Expr::new(ExprKind::AssignLocal {
        reg: 2,
        value: Some(next),
        compound_op: None,
        compound_value: None,
        ty: None,
        hide_value: false,
        declared_ty: None,
    });
    Stmt::While {
        cond: vec![hn],
        body: vec![Stmt::Expr(set_local)],
        label: None,
        line: 0,
        loop_id: 1,
    }
}

#[test]
fn check_loop_enumeration_recognition() {
    let hooks = Rc::new(Avm2Graph {
        code: Rc::new(RefCell::new(Avm2Code::new())),
        abc: Rc::new(make_abc()),
        body: None,
        swf_version: 10,
        abc_index: None,
    });
    let graph = Graph::new_with_hooks(None, None, Vec::new(), 0, hooks);
    let local_data = Avm2LocalData::new();
    let mut stack = TranslateStack::new(None);

    // Seam behavior: the loop statement passes through
    // unchanged (recognition lives in the IR
    // final-process enumeration re-check).
    let output = stmt_list_from(vec![Stmt::Expr(local_expr(0))]);
    let result = graph
        .check_loop_item(
            &output,
            &enumeration_while(0),
            &local_data,
            &[],
            &[],
            &mut stack,
        )
        .expect("loop item kept");
    assert!(
        matches!(result, Stmt::While { .. }),
        "seam: enumeration recognition deferred to final process"
    );

    // Mismatched collection: while item returned unchanged.
    let output = stmt_list_from(vec![Stmt::Expr(local_expr(0))]);
    let result = graph
        .check_loop_item(
            &output,
            &enumeration_while(9),
            &local_data,
            &[],
            &[],
            &mut stack,
        )
        .expect("loop item kept");
    assert!(
        matches!(result, Stmt::While { .. }),
        "mismatched enumeration leaves the while item"
    );
}
