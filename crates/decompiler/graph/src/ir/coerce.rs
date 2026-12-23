// SPDX-License-Identifier: LGPL-3.0-or-later
//! Genco printer coercion/display decisions (split from `ops.rs`).

use super::names::PrintCtx;
use super::query;
use super::{ExprKind, ExprRef, Lit, TypeExpr};

/// Uncoerced inner expression (coerce/convert layers).
#[must_use]
pub fn strip_coerce(mut expr: &ExprRef) -> &ExprRef {
    while let ExprKind::Coerce { value, .. } | ExprKind::Convert { value, .. } = &expr.kind {
        expr = value;
    }
    expr
}

/// Resolves the `handleSetCoerce` value (set_type_ins.rs:49-79).
#[must_use]
pub fn resolve_set_coerce_value<'a>(value: &'a ExprRef, ty: Option<&TypeExpr>) -> &'a ExprRef {
    let inner = match (&value.kind, ty) {
        (
            ExprKind::Convert {
                value: inner,
                ty: ty2,
            }
            | ExprKind::Coerce {
                value: inner,
                ty: ty2,
                ..
            },
            Some(target),
        ) => {
            let type_equals = ty2.is_type_item
                && target.is_type_item
                && ty2.key.is_some()
                && ty2.key == target.key;
            let inner_unbounded = query::return_type_name(inner).is_none();
            let int_or_uint = target.is_type_item
                && ["int", "uint"].iter().any(|name| {
                    query::canonical_type_key(name).is_some_and(|k| target.key.as_ref() == Some(&k))
                });
            let inner_is_number = query::return_type_is_type_item(inner)
                && query::canonical_type_key("Number")
                    .is_some_and(|k| query::return_type_key(inner).as_ref() == Some(&k));
            if (type_equals && inner_unbounded) || (int_or_uint && inner_is_number) {
                Some(inner)
            } else {
                None
            }
        }
        _ => None,
    };
    inner.unwrap_or(value)
}

#[must_use]
pub fn needs_coerce(ctx: &PrintCtx, expr: &ExprRef, implicit_coerce: &str) -> bool {
    if implicit_coerce.is_empty() || !ctx.has_abc {
        return false;
    }
    let ret = query::return_type_name(expr);
    let ret_str_owned;
    let ret_str = if ret.is_some() && query::return_type_is_type_item(expr) {
        ret_str_owned = ret.as_deref().unwrap_or("").to_string();
        &ret_str_owned
    } else {
        ""
    };
    !(ret.is_none()
        || implicit_coerce == ret_str
        || (matches!(implicit_coerce, "int" | "uint" | "Number")
            && matches!(ret_str, "int" | "uint" | "Number"))
        || (implicit_coerce == "Boolean" && ret_str != "Function"))
}

/// Convert/Coerce display decision (convert_avm2_item.rs
/// appendTo; coerce default arm is the downcast flag).
#[must_use]
pub fn display_convert(ty: &str, value: &ExprRef, is_coerce: bool, downcast: bool) -> bool {
    let ret = query::return_type_name(value);
    let ret_is =
        |name: &str| ret.as_deref() == Some(name) && query::return_type_is_type_item(value);
    match ty {
        "Boolean" => !ret_is("Boolean"),
        "Number" => !ret_is("int") && !ret_is("Number") && !ret_is("uint"),
        "float" => !ret_is("int") && !ret_is("float") && !ret_is("uint"),
        "int" => !ret_is("int"),
        "uint" => {
            if ret_is("int")
                && let ExprKind::Lit(Lit::Int(v, _, _)) = value.kind
            {
                v < 0
            } else {
                !ret_is("uint")
            }
        }
        "String" => {
            if is_coerce {
                downcast
            } else {
                !ret_is("String") && !ret_is("null")
            }
        }
        _ => {
            if is_coerce {
                downcast
            } else {
                true
            }
        }
    }
}
