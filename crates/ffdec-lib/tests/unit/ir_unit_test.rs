// SPDX-License-Identifier: LGPL-3.0-or-later
//!  unit tests: IR shape/eval/simplify/names
//! passes and old->IR conversion on constructed items
//! (dual-render against old `appendTo`/`getResult`).

use std::collections::HashMap;
use std::rc::Rc;

use ffdec_lib::flash::EcmaValue;
use ffdec_lib::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
use ffdec_lib::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
use ffdec_lib::flash::abc::avm2::model::operations::add_avm2_item::AddAvm2Item;
use ffdec_lib::flash::abc::avm2::model::operations::divide_avm2_item::DivideAvm2Item;
use ffdec_lib::graph::graph::cmd_list::{cmd_list_from, cmd_snapshot};
use ffdec_lib::graph::graph_target_item::GraphTargetItem;
use ffdec_lib::graph::model::local_data::LocalData;
use ffdec_lib::graph::translate_stack::TranslateStack;
use ffdec_lib::ir::convert::{ConvertCtx, convert_expr};
use ffdec_lib::ir::eval::{EvalCtx, eval_const};
use ffdec_lib::ir::names::PrintCtx;
use ffdec_lib::ir::shape::{Prec, WrapSide, precedence, wraps};
use ffdec_lib::ir::simplify::simplify;
use ffdec_lib::ir::tokens::expr_text;
use ffdec_lib::ir::{BinOp, Dialect, Expr, ExprKind, Lit, UnOp};

fn ensure_unit() {
    if ffdec_lib::graph::item_arena::current_arena().is_none() {
        let (_arena, guard) = ffdec_lib::graph::item_arena::open_unit();
        std::mem::forget(guard);
    }
}

fn int_item(v: i32) -> Box<dyn GraphTargetItem> {
    Box::new(IntegerValueAvm2Item::new(None, None, v))
}

fn local_item(reg: i32) -> Box<dyn GraphTargetItem> {
    Box::new(LocalRegAvm2Item::new(None, None, reg, None, None))
}

fn render_old(item: &dyn GraphTargetItem, ld: &LocalData) -> String {
    let writer = item.tokens(ld).render_as3();
    writer.as_str().to_string()
}

fn render_new(
    ctx: &mut ConvertCtx<'_>,
    item: &dyn GraphTargetItem,
    ld: &LocalData,
) -> (String, ffdec_lib::ir::ExprRef) {
    let converted = convert_expr(
        ctx,
        ffdec_lib::graph::item_arena::alloc_current(item.clone_box()),
    );
    let print_ctx = PrintCtx::from_local_data(ld, Dialect::As3);
    let text = expr_text(&print_ctx, &converted);
    (text, converted)
}

fn normalize(text: &str) -> String {
    // Layout comes from genco-as3 (`if (c) {` vs the old `if(c){`):
    // compare token content only.
    text.split_whitespace().collect()
}

#[test]
fn recorded_ir_survives_graph_item_clone() {
    let mut stack = TranslateStack::new(None);
    let ir = Expr::new(ExprKind::Lit(Lit::Int(7, Rc::from("7"), false)));
    stack.push_ir(
        ffdec_lib::graph::item_arena::alloc_current(int_item(7)),
        ir.clone(),
    );

    let cloned = stack.peek_ref_rc().expect("pushed item").clone_box();
    let recorded = cloned.base().recorded_ir.as_ref().expect("recorded IR");
    assert!(Rc::ptr_eq(recorded, &ir));
}

#[test]
fn recorded_ir_survives_cmd_list_snapshot() {
    let ir = Expr::new(ExprKind::Lit(Lit::Int(9, Rc::from("9"), false)));
    let mut item = int_item(9);
    item.base_mut().recorded_ir = Some(ir.clone());
    let snapshot = cmd_snapshot(&cmd_list_from(vec![item]));
    let stored = snapshot[0]
        .base()
        .recorded_ir
        .as_ref()
        .expect("CmdList preserves IR");
    assert!(Rc::ptr_eq(stored, &ir));
}

#[test]
fn local_reg_clone_preserves_explicit_computed_ir() {
    let ir = Expr::new(ExprKind::Lit(Lit::Int(7, Rc::from("7"), false)));
    let mut local = LocalRegAvm2Item::new(
        None,
        None,
        2,
        Some(ffdec_lib::graph::item_arena::alloc_current(int_item(7))),
        None,
    );
    local.set_computed_ir(Some(ir.clone()));
    let cloned = local.clone();
    assert!(Rc::ptr_eq(
        cloned.computed_ir.as_ref().expect("computed IR"),
        &ir
    ));
}

#[test]
fn local_conversion_shares_recorded_computed_value() {
    let ld = LocalData::new();
    let ir = Expr::new(ExprKind::Lit(Lit::Int(7, Rc::from("7"), false)));
    let mut local = LocalRegAvm2Item::new(
        None,
        None,
        2,
        Some(ffdec_lib::graph::item_arena::alloc_current(int_item(7))),
        None,
    );
    local.set_computed_ir(Some(ir.clone()));
    let converted = convert_expr(
        &mut ConvertCtx::new(&ld, Dialect::As3),
        ffdec_lib::graph::item_arena::alloc_current(Box::new(local.clone())),
    );
    let ExprKind::Local {
        computed: Some(value),
        ..
    } = &converted.kind
    else {
        panic!("expected computed local");
    };
    assert!(Rc::ptr_eq(value, &ir));
}

#[test]
fn invert_comparisons_preserves_unknown_evaluation() {
    let unknown = Expr::new(ExprKind::Local {
        reg: 1,
        computed: None,
        ty: None,
        declared_ty: None,
    });
    let value = Expr::new(ExprKind::Lit(Lit::Int(7, Rc::from("7"), false)));
    for (op, expected) in [
        (BinOp::Eq, BinOp::Neq),
        (BinOp::Neq, BinOp::Eq),
        (BinOp::StrictEq, BinOp::StrictNeq),
        (BinOp::StrictNeq, BinOp::StrictEq),
        (BinOp::Lt, BinOp::Ge),
        (BinOp::Le, BinOp::Gt),
        (BinOp::Gt, BinOp::Le),
        (BinOp::Ge, BinOp::Lt),
    ] {
        let expr = Expr::new(ExprKind::Binary {
            op,
            left: unknown.clone(),
            right: value.clone(),
            coerce_left: None,
            coerce_right: None,
        });
        let inverted = ffdec_lib::ir::query::invert(&expr);
        assert!(matches!(inverted.kind, ExprKind::Binary { op, .. } if op == expected));
        assert_eq!(eval_const(&inverted, &mut EvalCtx::new()), None);
    }
}

#[test]
fn ir_divide_by_zero_quirk_matches_old() {
    ensure_unit();
    // DivideAvm2Item.getResult: left<0 -> -inf, >0 -> +inf,
    // else NaN (Java quirk preserved in eval.rs).
    let ld = LocalData::new();
    let mut ctx = ConvertCtx::new(&ld, Dialect::As3);
    ctx.check_eval = true;
    for (left, expect_inf_sign) in [(8, 1.0f64), (-8, f64::NEG_INFINITY.signum()), (0, f64::NAN)] {
        let old = DivideAvm2Item::new(
            None,
            None,
            ffdec_lib::graph::item_arena::alloc_current(int_item(left)),
            ffdec_lib::graph::item_arena::alloc_current(int_item(0)),
        );
        let old_result = old.get_result();
        let (_text, converted) = render_new(&mut ctx, &old, &ld);
        let mut eval_ctx = EvalCtx::new();
        let new_result = eval_const(&converted, &mut eval_ctx);
        let nan_eq = matches!(
            (&old_result, &new_result),
            (Some(EcmaValue::Number(a)), Some(EcmaValue::Number(b))) if a.is_nan() && b.is_nan()
        );
        assert!(
            nan_eq || old_result == new_result,
            "div {left}/0: {old_result:?} vs {new_result:?}"
        );
        match new_result {
            Some(EcmaValue::Number(v)) => {
                if expect_inf_sign.is_nan() {
                    assert!(v.is_nan());
                } else {
                    assert_eq!(v, expect_inf_sign * f64::INFINITY);
                }
            }
            other => panic!("expected Number, got {other:?}"),
        }
    }
    assert_eq!(
        ctx.report.eval_mismatches, 0,
        "{:?}",
        ctx.report.eval_mismatch_examples
    );
}

#[test]
fn ir_binary_precedence_parens_match_old() {
    ensure_unit();
    // (a + b) / 2 and 8 / (4 / 2): central precedence
    // reproduces BinaryOpItemBase paren rules exactly.
    let ld = LocalData::new();
    let mut ctx = ConvertCtx::new(&ld, Dialect::As3);
    let add = AddAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(local_item(1)),
        ffdec_lib::graph::item_arena::alloc_current(local_item(2)),
    );
    let old = DivideAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(Box::new(add)),
        ffdec_lib::graph::item_arena::alloc_current(int_item(2)),
    );
    assert_eq!(
        normalize(&render_old(&old, &ld)),
        normalize("(_loc1_ + _loc2_) / 2")
    );
    let (new_text, _) = render_new(&mut ctx, &old, &ld);
    assert_eq!(normalize(&new_text), normalize(&render_old(&old, &ld)));

    let inner = DivideAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(int_item(4)),
        ffdec_lib::graph::item_arena::alloc_current(int_item(2)),
    );
    let old2 = DivideAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(int_item(8)),
        ffdec_lib::graph::item_arena::alloc_current(Box::new(inner)),
    );
    let (new_text2, _) = render_new(&mut ctx, &old2, &ld);
    assert_eq!(normalize(&new_text2), normalize(&render_old(&old2, &ld)));
    assert_eq!(normalize(&new_text2), normalize("8 / (4 / 2)"));
}

#[test]
fn ir_shape_precedence_single_source() {
    let add = Expr::new(ExprKind::Binary {
        op: BinOp::Add,
        left: Expr::new(ExprKind::Lit(Lit::Int(1, Rc::from("1"), false))),
        right: Expr::new(ExprKind::Lit(Lit::Int(2, Rc::from("2"), false))),
        coerce_left: None,
        coerce_right: None,
    });
    assert_eq!(precedence(&add), Prec::Additive);
    assert!(wraps(&add, Prec::Multiplicative, WrapSide::Left));
    assert!(!wraps(&add, Prec::Additive, WrapSide::Left));
    let neg = Expr::new(ExprKind::Unary {
        op: UnOp::Neg,
        operand: add.clone(),
        ty: None,
    });
    assert_eq!(precedence(&neg), Prec::Unary);
}

#[test]
fn ir_simplify_folds_compile_time_root() {
    let expr = Expr::new(ExprKind::Binary {
        op: BinOp::Add,
        left: Expr::new(ExprKind::Lit(Lit::Int(1, Rc::from("1"), false))),
        right: Expr::new(ExprKind::Lit(Lit::Int(2, Rc::from("2"), false))),
        coerce_left: None,
        coerce_right: None,
    });
    let mut ctx = EvalCtx::new();
    let simplified = simplify(&expr, "", &mut ctx);
    match &simplified.kind {
        ExprKind::Lit(Lit::Int(3, ..)) => {}
        other => panic!("expected folded 3, got {other:?}"),
    }
    // Simple roots stay put under empty coerce.
    let simple = Expr::new(ExprKind::Lit(Lit::Int(7, Rc::from("7"), false)));
    let kept = simplify(&simple, "", &mut ctx);
    assert!(Rc::ptr_eq(&kept, &simple));
}

#[test]
fn ir_bundled_call_parse_int_radix_bug() {
    // CallAVM2Item bundled parseInt reads args[0] as the
    // radix when a second argument is present.
    let callee = Expr::new(ExprKind::GetLex {
        display: Rc::from("parseInt"),
        raw: Rc::from("parseInt"),
        ty: None,
        call_type: None,
    });
    let call = Expr::new(ExprKind::Call {
        callee,
        args: vec![
            Expr::new(ExprKind::Lit(Lit::Str(Rc::from("42")))),
            Expr::new(ExprKind::Lit(Lit::Int(10, Rc::from("10"), false))),
        ],
        receiver: None,
    });
    let mut ctx = EvalCtx::new();
    let got = eval_const(&call, &mut ctx);
    let expect = ffdec_lib::flash::ecma::ecma_script::parse_int(
        &EcmaValue::Str("42".to_string()),
        &EcmaValue::Str("42".to_string()),
    );
    // Radix bug makes both NaN (radix 42 invalid); a
    // fixed implementation would give 42 instead.
    assert!(
        matches!((&got, &expect), (Some(EcmaValue::Number(a)), EcmaValue::Number(b)) if a.is_nan() && b.is_nan()),
        "got {got:?} expect {expect:?}"
    );
    // Null-arg quirk: a bundled call whose argument does
    // not evaluate returns Bool(false) upstream; here the
    // argument (a local) is not compile-time, so the gate
    // declines entirely.
    let call2 = Expr::new(ExprKind::Call {
        callee: Expr::new(ExprKind::GetLex {
            display: Rc::from("parseInt"),
            raw: Rc::from("parseInt"),
            ty: None,
            call_type: None,
        }),
        args: vec![Expr::new(ExprKind::Local {
            reg: 1,
            computed: None,
            ty: None,
            declared_ty: None,
        })],
        receiver: None,
    });
    assert_eq!(eval_const(&call2, &mut ctx), None);
}

#[test]
fn ir_names_pass_resolves_registers() {
    let mut ld = LocalData::new();
    ld.local_reg_names.insert(2, "myVar".to_string());
    let ctx = PrintCtx::from_local_data(&ld, Dialect::As3);
    assert_eq!(ctx.reg_name(2), "myVar");
    assert_eq!(ctx.reg_name(0), "this");
    assert_eq!(ctx.reg_name(7), "_loc7_");
    let _ = HashMap::<i32, String>::new();
}

#[test]
fn ir_stack_dual_carry_push_auto_pop_ir() {
    //  foundation: flipped producers record IR
    // alongside the transitional old item; pop_ir returns
    // the recorded Rc (identity sharing), converts on
    // demand for unflipped pushes.
    use ffdec_lib::graph::translate_stack::TranslateStack;
    let ld = LocalData::new();
    let mut stack = TranslateStack::new(None);
    stack.push_auto(
        ffdec_lib::graph::item_arena::alloc_current(Box::new(IntegerValueAvm2Item::new(
            None, None, 180,
        ))),
        &ld,
        Dialect::As3,
    );
    let peeked = stack.peek_ir(&ld, Dialect::As3).expect("peeked ir");
    assert!(
        matches!(&peeked.kind, ExprKind::Lit(Lit::Int(180, f, true)) if f.as_ref() == "3 * 60"),
        "smart-format int: {:?}",
        peeked.kind
    );
    let popped = stack.pop_ir(&ld, Dialect::As3).expect("popped ir");
    assert!(Rc::ptr_eq(&peeked, &popped), "recorded IR shared by Rc");
    assert!(stack.pop().is_none());

    stack.push(ffdec_lib::graph::item_arena::alloc_current(Box::new(
        IntegerValueAvm2Item::new(None, None, 7),
    )));
    let converted = stack
        .pop_ir(&ld, Dialect::As3)
        .expect("converted on demand");
    assert!(matches!(
        converted.kind,
        ExprKind::Lit(Lit::Int(7, _, false))
    ));
}
