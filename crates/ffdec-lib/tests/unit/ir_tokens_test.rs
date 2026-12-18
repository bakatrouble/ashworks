// SPDX-License-Identifier: LGPL-3.0-or-later
//! FLEX-275 S3 genco-as3 token printer: initial migration slice.

use std::rc::Rc;

use ffdec_lib::flash::helpers::graph_text_writer::GraphTextWriter;
use ffdec_lib::graph::model::local_data::LocalData;
use ffdec_lib::ir::names::PrintCtx;
use ffdec_lib::ir::print_expr::print_expr;
use ffdec_lib::ir::{BinOp, Dialect, Expr, ExprKind, ExprRef, Lit, ObjectPair, TypeExpr, UnOp};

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

#[allow(clippy::expect_used, reason = "test assertion helper")]
fn check(print_ctx: &PrintCtx, exprs: &[(&str, &ExprRef)]) {
    for (label, expr) in exprs {
        assert!(
            ffdec_lib::ir::tokens::supports(expr),
            "supports failed: {label}"
        );
        let mut old = GraphTextWriter::new();
        print_expr(print_ctx, &mut old, expr);
        let new = ffdec_lib::ir::tokens::expr_tokens(print_ctx, expr)
            .to_string()
            .expect("genco format");
        assert_eq!(
            normalize(old.as_str()),
            normalize(&new),
            "{label}: old={} new={}",
            old.as_str(),
            new
        );
    }
}

#[test]
#[allow(
    clippy::too_many_lines,
    reason = "one matrix over every remaining expression kind"
)]
fn genco_tokens_match_printer_for_remaining_expression_kinds() {
    let ld = LocalData::new();
    let ctx = PrintCtx::from_local_data(&ld, Dialect::As3);
    let local = Expr::new(ExprKind::Local {
        reg: 2,
        computed: None,
        ty: None,
    });
    let int1 = Expr::new(ExprKind::Lit(Lit::Int(1, Rc::from("1"), false)));
    let str_ = Expr::new(ExprKind::Lit(Lit::Str(Rc::from("a'b\n"))));
    let null = Expr::new(ExprKind::Lit(Lit::Null));
    let name = Expr::new(ExprKind::NameExpr {
        text: Rc::from("foo"),
        name: None,
        namespace: None,
    });
    let member = Expr::new(ExprKind::Member {
        base: Some(local.clone()),
        display: Rc::from("bar"),
        dot: true,
        null_cond: false,
        eval_name: None,
        ty: None,
        call_type: None,
    });
    let paren = Expr::new(ExprKind::Paren(local.clone()));
    let comma = Expr::new(ExprKind::Comma(vec![local.clone(), int1.clone()]));
    let conditional = Expr::new(ExprKind::Conditional {
        cond: Expr::new(ExprKind::Unary {
            op: UnOp::Not,
            operand: Expr::new(ExprKind::Unary {
                op: UnOp::Not,
                operand: local.clone(),
                ty: None,
            }),
            ty: None,
        }),
        then_: local.clone(),
        else_: int1.clone(),
    });
    let assign = Expr::new(ExprKind::Assign {
        target: member.clone(),
        value: Some(local.clone()),
        compound: None,
        ty: None,
    });
    let assign_compound = Expr::new(ExprKind::Assign {
        target: member.clone(),
        value: Some(int1.clone()),
        compound: Some(Rc::from("+")),
        ty: None,
    });
    let assign_local = Expr::new(ExprKind::AssignLocal {
        reg: 2,
        value: Some(local.clone()),
        compound_op: None,
        compound_value: None,
        ty: None,
        hide_value: false,
    });
    let assign_local_compound = Expr::new(ExprKind::AssignLocal {
        reg: 2,
        value: None,
        compound_op: Some(Rc::from("-")),
        compound_value: Some(int1.clone()),
        ty: None,
        hide_value: false,
    });
    let object_one = Expr::new(ExprKind::ObjectLit(vec![ObjectPair {
        name: name.clone(),
        name_paren: false,
        value: conditional.clone(),
    }]));
    let object_two = Expr::new(ExprKind::ObjectLit(vec![
        ObjectPair {
            name: name.clone(),
            name_paren: true,
            value: local.clone(),
        },
        ObjectPair {
            name: name.clone(),
            name_paren: false,
            value: int1.clone(),
        },
    ]));
    let inc_plain = Expr::new(ExprKind::IncAmt {
        value: local.clone(),
        increment: true,
        integer: false,
        value_is_int: false,
    });
    let inc_int = Expr::new(ExprKind::IncAmt {
        value: local.clone(),
        increment: false,
        integer: true,
        value_is_int: false,
    });
    let inc_int_value = Expr::new(ExprKind::IncAmt {
        value: local.clone(),
        increment: true,
        integer: true,
        value_is_int: true,
    });
    let get_def = Expr::new(ExprKind::GetDefByName {
        qualified: true,
        ns_prefix: Some(Rc::from("ns")),
        name: local.clone(),
    });
    let super_member = Expr::new(ExprKind::SuperMember {
        prefix: Some(local.clone()),
        name: name.clone(),
    });
    let super_call = Expr::new(ExprKind::SuperCall {
        prefix: None,
        name: name.clone(),
        args: vec![int1.clone()],
    });
    let super_construct = Expr::new(ExprKind::SuperConstruct {
        prefix: Some(local.clone()),
        args: vec![local.clone(), int1.clone()],
    });
    let find = Expr::new(ExprKind::FindProperty { name: name.clone() });
    let delete = Expr::new(ExprKind::Delete {
        target: member.clone(),
    });
    let apply = Expr::new(ExprKind::ApplyType {
        object: local.clone(),
        params: vec![null.clone(), local.clone()],
    });
    let descendants = Expr::new(ExprKind::Descendants {
        object: member.clone(),
        name: name.clone(),
    });
    let next = Expr::new(ExprKind::Next {
        value: true,
        index: int1.clone(),
        obj: local.clone(),
        local_reg: None,
    });
    let next_local = Expr::new(ExprKind::Next {
        value: false,
        index: int1.clone(),
        obj: local.clone(),
        local_reg: Some(local.clone()),
    });
    let has_next = Expr::new(ExprKind::HasNext {
        obj: Some(local.clone()),
        index: None,
    });
    let check_filter = Expr::new(ExprKind::CheckFilter {
        object: local.clone(),
    });
    let get_var = Expr::new(ExprKind::GetVariable {
        name: name.clone(),
        computed: None,
    });
    let pop = Expr::new(ExprKind::Pop(None));
    let pop_value = Expr::new(ExprKind::Pop(Some(member.clone())));
    let array = Expr::new(ExprKind::ArrayLit(vec![int1.clone(), local.clone()]));
    let opaque = Expr::new(ExprKind::Opaque {
        name: Rc::from("Test"),
        rendered: Rc::from("raw()"),
        prec: 0,
    });
    let misc: Vec<ExprRef> = vec![
        Expr::new(ExprKind::This {
            display: Rc::from("this"),
            class_last: None,
            basic_object: false,
            ty: None,
        }),
        Expr::new(ExprKind::GetLex {
            display: Rc::from("lex"),
            raw: Rc::from("lex"),
            ty: None,
            call_type: None,
        }),
        Expr::new(ExprKind::Slot {
            display: Rc::from("slot"),
            scope: None,
            ty: None,
        }),
        Expr::new(ExprKind::FunctionRef {
            display: Rc::from("fn"),
        }),
        Expr::new(ExprKind::Global),
        Expr::new(ExprKind::Swap),
        Expr::new(ExprKind::Default),
        Expr::new(ExprKind::Empty),
    ];
    let all: Vec<(&str, ExprRef)> = vec![
        ("str", str_),
        ("paren", paren),
        ("comma", comma),
        ("conditional", conditional),
        ("assign", assign),
        ("assign_compound", assign_compound),
        ("assign_local", assign_local),
        ("assign_local_compound", assign_local_compound),
        ("object_one", object_one),
        ("object_two", object_two),
        ("inc_plain", inc_plain),
        ("inc_int", inc_int),
        ("inc_int_value", inc_int_value),
        ("get_def", get_def),
        ("super_member", super_member),
        ("super_call", super_call),
        ("super_construct", super_construct),
        ("find", find),
        ("delete", delete),
        ("apply", apply),
        ("descendants", descendants),
        ("next", next),
        ("next_local", next_local),
        ("has_next", has_next),
        ("check_filter", check_filter),
        ("get_var", get_var),
        ("pop", pop),
        ("pop_value", pop_value),
        ("array", array),
        ("opaque", opaque),
    ];
    let refs: Vec<(&str, &ExprRef)> = all.iter().map(|(l, e)| (*l, e)).collect();
    check(&ctx, &refs);
    let misc_refs: Vec<(&str, &ExprRef)> = misc
        .iter()
        .enumerate()
        .map(|(i, e)| {
            (
                match i {
                    0 => "this",
                    1 => "getlex",
                    2 => "slot",
                    3 => "fnref",
                    4 => "global",
                    5 => "swap",
                    6 => "default",
                    _ => "empty",
                },
                e,
            )
        })
        .collect();
    check(&ctx, &misc_refs);
}
