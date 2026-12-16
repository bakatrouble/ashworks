//! `new` initializers in field declarations and parameter
//! defaults: the expression half of the compile surface. Messages
//! probed against the reference binary: field initializers report
//! a failed `new` twice (`Call to a possibly undefined method …` /
//! `Access of undefined property …`), parameter defaults report it
//! once plus `Parameter initializer unknown or is not a
//! compile-time constant.`

use asc_frontend::ast::{Expr, ExprKind, XmlPart};

use crate::resolve::candidates_for;
use crate::surface::{BUILTINS, NewCtx, RefKind, RefStage, Surface, SurfaceRef, type_refs};

/// Walk one surface initializer expression collecting every
/// nested `new` reference (method bodies are not surface).
pub(crate) fn collect_news(
    src: &str,
    pkg: &str,
    imports: &[String],
    expr: &Expr,
    ctx: NewCtx,
    surface: &mut Surface,
) {
    match &expr.kind {
        ExprKind::New { callee, args } => {
            classify_callee(src, pkg, imports, callee, ctx, surface);
            for arg in args {
                collect_news(src, pkg, imports, arg, ctx, surface);
            }
        }
        ExprKind::Call { callee, args } => {
            collect_news(src, pkg, imports, callee, ctx, surface);
            for arg in args {
                collect_news(src, pkg, imports, arg, ctx, surface);
            }
        }
        ExprKind::Array(items) | ExprKind::Paren(items) => {
            for item in items {
                collect_news(src, pkg, imports, item, ctx, surface);
            }
        }
        ExprKind::Vector { ty, items } => {
            type_refs(
                src,
                pkg,
                imports,
                ty,
                RefStage::Field,
                RefKind::Type,
                surface,
            );
            for item in items {
                collect_news(src, pkg, imports, item, ctx, surface);
            }
        }
        ExprKind::Object(pairs) => {
            for (_, value) in pairs {
                collect_news(src, pkg, imports, value, ctx, surface);
            }
        }
        ExprKind::Binary { left, right, .. } => {
            collect_news(src, pkg, imports, left, ctx, surface);
            collect_news(src, pkg, imports, right, ctx, surface);
        }
        ExprKind::Conditional {
            cond,
            then_branch,
            else_branch,
        } => {
            collect_news(src, pkg, imports, cond, ctx, surface);
            collect_news(src, pkg, imports, then_branch, ctx, surface);
            collect_news(src, pkg, imports, else_branch, ctx, surface);
        }
        ExprKind::Assign { target, value, .. } => {
            collect_news(src, pkg, imports, target, ctx, surface);
            collect_news(src, pkg, imports, value, ctx, surface);
        }
        ExprKind::Unary { operand, .. }
        | ExprKind::Void(operand)
        | ExprKind::Delete(operand)
        | ExprKind::Box(operand)
        | ExprKind::ToObject(operand) => {
            collect_news(src, pkg, imports, operand, ctx, surface);
        }
        ExprKind::Coerce { expr, .. } => {
            collect_news(src, pkg, imports, expr, ctx, surface);
        }
        ExprKind::As { value, ty }
        | ExprKind::Is { value, ty }
        | ExprKind::InstanceOf { value, ty } => {
            collect_news(src, pkg, imports, value, ctx, surface);
            type_refs(
                src,
                pkg,
                imports,
                ty,
                RefStage::Field,
                RefKind::Type,
                surface,
            );
        }
        ExprKind::Member { base, .. } => {
            collect_news(src, pkg, imports, base, ctx, surface);
        }
        ExprKind::Xml { parts, .. } => {
            for part in parts {
                if let XmlPart::Expr(inner) = part {
                    collect_news(src, pkg, imports, inner, ctx, surface);
                }
            }
        }
        _ => {}
    }
}

fn classify_callee(
    src: &str,
    pkg: &str,
    imports: &[String],
    callee: &Expr,
    ctx: NewCtx,
    surface: &mut Surface,
) {
    let text = src
        .get(callee.span.offset..callee.span.end())
        .unwrap_or_default()
        .trim();
    let start = callee.span.offset;
    if is_ident(text) {
        if BUILTINS.contains(&text) {
            return;
        }
        let call = format!("Call to a possibly undefined method {text}.");
        let diagnostics = match ctx {
            // Field initializers report the call twice (probed).
            NewCtx::FieldInit => vec![(start, call.clone()), (start, call)],
            NewCtx::ParamDefault => vec![
                (start, call),
                (
                    start,
                    "Parameter initializer unknown or is not a compile-time constant.".to_string(),
                ),
            ],
        };
        surface.refs.push(SurfaceRef {
            stage: RefStage::Field,
            candidates: candidates_for(pkg, imports, text),
            diagnostics,
        });
        return;
    }
    // Dotted callee (`other.Thing`): the first segment must itself
    // be a bound type name; a package path alone is not a value
    // (probed: `Access of undefined property other.`).
    if text.contains("::") {
        return;
    }
    let segments: Vec<&str> = text.split('.').map(str::trim).collect();
    if segments.len() < 2 || !segments.iter().all(|s| is_ident(s)) {
        return;
    }
    let first = segments[0];
    if BUILTINS.contains(&first) {
        return;
    }
    let leaf_off = text.rfind('.').map_or(0, |pos| pos + 1);
    let access = format!("Access of undefined property {first}.");
    let diagnostics = match ctx {
        NewCtx::FieldInit => vec![(start, access.clone()), (start, access)],
        NewCtx::ParamDefault => vec![
            (start, access),
            (
                start + leaf_off,
                "Parameter initializer unknown or is not a compile-time constant.".to_string(),
            ),
        ],
    };
    surface.refs.push(SurfaceRef {
        stage: RefStage::Field,
        candidates: candidates_for(pkg, imports, first),
        diagnostics,
    });
}

fn is_ident(text: &str) -> bool {
    !text.is_empty()
        && text
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || matches!(c, '_' | '$'))
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '$'))
}
