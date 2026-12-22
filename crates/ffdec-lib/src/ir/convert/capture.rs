// SPDX-License-Identifier: LGPL-3.0-or-later
//! Opaque capture, type conversion and eval cross-check helpers
//! of the converter (split from `mod.rs`).

use super::{
    ConvertCtx, EcmaValue, Expr, ExprKind, ExprRef, Rc, TypeExpr, UnboundedTypeItem, eval,
};

/// Whether the old item has visited children (opaque
/// legality: childless pure-text only).
#[must_use]
pub fn has_children(item: crate::graph::item_arena::ItemId) -> bool {
    struct Count(usize);
    impl crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface for Count {
        fn visit(&mut self, _item: crate::graph::item_arena::ItemId) -> bool {
            self.0 += 1;
            true
        }
    }
    let mut counter = Count(0);
    let item_rc = crate::graph::unit_arena::must_rc(item);
    item_rc.visit_children(&mut counter);
    counter.0 > 0
}

/// Opaque fallback capture (counted in the report).
pub fn opaque(
    ctx: &mut ConvertCtx<'_>,
    item_id: crate::graph::item_arena::ItemId,
    label: &str,
) -> ExprRef {
    let rendered = ctx.render_text(item_id);
    let item_rc = crate::graph::unit_arena::must_rc(item_id);
    let item = &**item_rc;
    ctx.report.fallback_renders += 1;
    if has_children(item_id) {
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
#[must_use]
pub fn convert_ty(item: crate::graph::item_arena::ItemId) -> Option<TypeExpr> {
    let item_rc = crate::graph::unit_arena::must_rc(item);
    let text = crate::flash::abc::avm2::model::avm2_item::render_item_empty(item);
    let item = &**item_rc;
    if item.as_any().downcast_ref::<UnboundedTypeItem>().is_some() {
        return None;
    }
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
pub fn convert_ty_opt(item: Option<crate::graph::item_arena::ItemId>) -> Option<TypeExpr> {
    item.and_then(convert_ty)
}

/// Records one old-vs-new eval cross-check.
#[expect(
    clippy::float_cmp,
    reason = "NaN-aware Ecma equality (Java == semantics)"
)]
pub fn check_eval(
    ctx: &mut ConvertCtx<'_>,
    item_id: crate::graph::item_arena::ItemId,
    label: &str,
    converted: &ExprRef,
) {
    if !ctx.check_eval {
        return;
    }
    ctx.report.eval_checks += 1;
    let old = crate::graph::item_arena::with_item(item_id, |item| item.get_result()).flatten();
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

/// Fallback label for unmodelled types (arm labels are
/// preferred; this keys the report by concrete type id).
///
/// The label is the concrete type name: the first token of
/// the derived `Debug` output (throwaway converter; S4
/// deletes this with the converter). Only a bounded prefix
/// of that output is materialized: formatting the
/// whole item recursed through `IfItem`'s `GraphPartRef`
/// fields into the cyclic part graph and aborted the
/// process with a native stack overflow, and even acyclic
/// subtrees made every fallback node pay a full-subtree
/// render. The prefix writer errors once the buffer is
/// full, which the derived `Debug` impls propagate, so
/// formatting stops shortly after the type name instead of
/// walking the item tree. 256 bytes is far past the longest
/// item type name; the first token ends at the first
/// delimiter, which the struct/tuple headers write early.
#[must_use]
pub fn expr_label(item_id: crate::graph::item_arena::ItemId) -> String {
    /// `fmt::Write` sink keeping at most `limit` bytes, then
    /// erroring so the producer stops formatting.
    struct Prefix {
        buf: String,
        limit: usize,
    }

    impl std::fmt::Write for Prefix {
        fn write_str(&mut self, s: &str) -> std::fmt::Result {
            let room = self.limit.saturating_sub(self.buf.len());
            let take = &s[..s.floor_char_boundary(room)];
            self.buf.push_str(take);
            if take.len() < s.len() {
                Err(std::fmt::Error)
            } else {
                Ok(())
            }
        }
    }

    let item_rc = crate::graph::unit_arena::must_rc(item_id);
    let item = &**item_rc;
    let mut sink = Prefix {
        buf: String::new(),
        limit: 256,
    };
    let _ = std::fmt::write(&mut sink, format_args!("{item:?}"));
    sink.buf
        .split([' ', '{', '('])
        .next()
        .unwrap_or("unknown")
        .to_string()
}
