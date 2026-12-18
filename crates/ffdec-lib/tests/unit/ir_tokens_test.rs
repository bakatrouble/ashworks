// SPDX-License-Identifier: LGPL-3.0-or-later
//! FLEX-275 S3 genco-as3 token printer: initial migration slice.

use std::rc::Rc;

use ffdec_lib::flash::helpers::graph_text_writer::GraphTextWriter;
use ffdec_lib::graph::model::local_data::LocalData;
use ffdec_lib::ir::names::PrintCtx;
use ffdec_lib::ir::print_expr::print_expr;
use ffdec_lib::ir::{BinOp, Dialect, Expr, ExprKind, Lit, TypeExpr, UnOp};

fn normalize(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace(" ;", ";")
        .replace(" ,", ",")
        .replace(" )", ")")
        .replace("( ", "(")
}

#[test]
fn genco_tokens_match_printer_for_initial_subset() {
    let ld = LocalData::new();
    let print_ctx = PrintCtx::from_local_data(&ld, Dialect::As3);
    let int7 = Expr::new(ExprKind::Lit(Lit::Int(7, Rc::from("7"), false)));
    let int3 = Expr::new(ExprKind::Lit(Lit::Int(3, Rc::from("3"), false)));
    let local = Expr::new(ExprKind::Local {
        reg: 2,
        computed: None,
        ty: None,
    });
    let add = Expr::new(ExprKind::Binary {
        op: BinOp::Add,
        left: int7.clone(),
        right: int3.clone(),
        coerce_left: None,
        coerce_right: None,
    });
    let mul = Expr::new(ExprKind::Binary {
        op: BinOp::Mul,
        left: add.clone(),
        right: int3.clone(),
        coerce_left: None,
        coerce_right: None,
    });
    let not = Expr::new(ExprKind::Unary {
        op: UnOp::Not,
        operand: local.clone(),
        ty: None,
    });
    let typeof_ = Expr::new(ExprKind::Unary {
        op: UnOp::TypeOf,
        operand: add,
        ty: None,
    });
    let temp = Expr::new(ExprKind::Temp {
        index: 4,
        value: None,
        dup_src: false,
        dup: false,
    });
    let dup = Expr::new(ExprKind::Temp {
        index: 0,
        value: Some(local.clone()),
        dup_src: false,
        dup: true,
    });

    let member = Expr::new(ExprKind::Member {
        base: Some(local.clone()),
        display: Rc::from("length"),
        dot: true,
        null_cond: false,
        eval_name: None,
        ty: None,
        call_type: None,
    });
    let index = Expr::new(ExprKind::Index {
        base: local.clone(),
        index: int3.clone(),
    });
    let call = Expr::new(ExprKind::Call {
        callee: member,
        args: vec![int3.clone(), local.clone()],
    });
    let coerced = Expr::new(ExprKind::Coerce {
        value: call,
        ty: TypeExpr::new("int"),
        display_downcast: false,
    });
    for expr in [&index, &coerced] {
        assert!(ffdec_lib::ir::tokens::supports(expr));
        let mut old = GraphTextWriter::new();
        print_expr(&print_ctx, &mut old, expr);
        let new = ffdec_lib::ir::tokens::expr_tokens(&print_ctx, expr)
            .to_string()
            .expect("genco format");
        assert_eq!(
            normalize(old.as_str()),
            normalize(&new),
            "expr={expr:?} old={} new={}",
            old.as_str(),
            new
        );
    }
    for expr in [&int7, &mul, &not, &typeof_, &temp, &dup] {
        assert!(ffdec_lib::ir::tokens::supports(expr));
        let mut old = GraphTextWriter::new();
        print_expr(&print_ctx, &mut old, expr);
        let new = ffdec_lib::ir::tokens::expr_tokens(&print_ctx, expr)
            .to_string()
            .expect("genco format");
        assert_eq!(normalize(old.as_str()), normalize(&new), "expr={expr:?}");
    }
}
