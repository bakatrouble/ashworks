// SPDX-License-Identifier: LGPL-3.0-or-later
//! Opaque capture, type conversion and eval cross-check helpers
//! of the converter (split from `mod.rs`).

use super::{
    ConvertCtx, EcmaValue, Expr, ExprKind, ExprRef, GraphTargetItem, Rc, TypeExpr,
    UnboundedTypeItem, eval,
};

/// Whether the old item has visited children (opaque
/// legality: childless pure-text only).
pub fn has_children(item: &dyn GraphTargetItem) -> bool {
    struct Count(usize);
    impl crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface for Count {
        fn visit(&mut self, _item: &dyn GraphTargetItem) -> bool {
            self.0 += 1;
            true
        }
    }
    let mut counter = Count(0);
    item.visit_children(&mut counter);
    counter.0 > 0
}

/// Opaque fallback capture (counted in the report).
pub fn opaque(ctx: &mut ConvertCtx<'_>, item: &dyn GraphTargetItem, label: &str) -> ExprRef {
    let rendered = ctx.render_text(item);
    ctx.report.fallback_renders += 1;
    if has_children(item) {
        *ctx.report
            .opaque_with_children
            .entry(label.to_string())
            .or_default() += 1;
    } else {
        *ctx.report
            .opaque_childless
            .entry(label.to_string())
            .or_default() += 1;
    }
    Expr::at(
        ExprKind::Opaque {
            name: Rc::from(label),
            rendered: Rc::from(rendered.as_str()),
            prec: item.get_precedence(),
        },
        item.get_line(),
    )
}

/// Converts an optional old type item (Java
/// `TypeItem`/`UnboundedTypeItem` -> IR `TypeExpr`).
pub fn convert_ty(item: &dyn GraphTargetItem) -> Option<TypeExpr> {
    if item.as_any().downcast_ref::<UnboundedTypeItem>().is_some() {
        return None;
    }
    let text = crate::flash::abc::avm2::model::avm2_item::render_item_empty(item);
    if text.is_empty() {
        None
    } else if let Some(type_item) = item
        .as_any()
        .downcast_ref::<crate::graph::type_item::TypeItem>()
    {
        Some(TypeExpr::type_item(
            &text,
            crate::ir::query::canonical_type_key_from_item(type_item),
        ))
    } else {
        Some(TypeExpr::new(&text))
    }
}

/// Converts an optional boxed type item.
#[must_use]
pub fn convert_ty_opt(item: Option<&dyn GraphTargetItem>) -> Option<TypeExpr> {
    item.and_then(convert_ty)
}

/// Records one old-vs-new eval cross-check.
#[allow(
    clippy::float_cmp,
    reason = "NaN-aware Ecma equality (Java == semantics)"
)]
pub fn check_eval(
    ctx: &mut ConvertCtx<'_>,
    item: &dyn GraphTargetItem,
    label: &str,
    converted: &ExprRef,
) {
    if !ctx.check_eval {
        return;
    }
    ctx.report.eval_checks += 1;
    let old = item.get_result();
    let new = eval::eval_const(converted, &mut ctx.eval);
    let equal = match (&old, &new) {
        (Some(EcmaValue::Number(a)), Some(EcmaValue::Number(b))) => {
            a == b || (a.is_nan() && b.is_nan())
        }
        _ => old == new,
    };
    if !equal {
        ctx.report.eval_mismatches += 1;
        if ctx.report.eval_mismatch_examples.len() < 30 {
            ctx.report
                .eval_mismatch_examples
                .push(format!("{label}: old={old:?} new={new:?}"));
        }
    }
}
