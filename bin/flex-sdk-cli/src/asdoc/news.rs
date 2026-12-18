//! Expression-position surface references: `new` initializers,
//! casts, `Vector.<T>` in expression position, root identifier
//! value references, member-access checks and function literals,
//! in field-initializer, parameter-default and body contexts.
//! Messages and stage placement probed against the reference
//! binary (see `docs/workflow/asdoc.md` §7).
//!
//! - Field initializers report each failure twice; bodies once.
//! - Parameter defaults additionally report
//!   `Parameter initializer unknown or is not a compile-time
//!   constant.` once per parameter (even when it resolves —
//!   probed), except calls to known user functions. The
//!   reference reports it at the initializer node's position
//!   (`ConstantEvaluator.java:3230`, `node.init.pos()`), where
//!   ASC node positions derive from the left operand (binary,
//!   conditional), the selector (member), the callee (call/new)
//!   or the token after the operand (unary); a bare `trace()`
//!   call parses to a positionless empty statement under the
//!   default `omitTrace` (`NodeFactory.java:274-283`,
//!   `SymbolTable.java:230`), so trace-rooted initializers
//!   report at file offset 0 (`(1): col: 1`). See
//!   `collect_param_default`.
//! - Casts (`as`/`is`/`instanceof`) report
//!   `Access of undefined property …`, not type-not-found.

use std::collections::{HashMap, HashSet};

use asc_frontend::ast::{Expr, ExprKind, SelectorKind, XmlPart};

use crate::asdoc::resolve::candidates_for;
use crate::asdoc::rootref::root_ref;
use crate::asdoc::surface::{
    BUILTINS, ClassInfo, NewCtx, RefStage, Surface, SurfaceRef, VALUE_BUILTINS, leaf_of,
};

pub(crate) const PARAM_INIT_MSG: &str =
    "Parameter initializer unknown or is not a compile-time constant.";

/// Lexical scope facts for expression walking.
pub(crate) struct ExprScope<'a> {
    pub locals: &'a HashSet<String>,
    pub local_types: &'a HashMap<String, String>,
    pub class: Option<&'a ClassInfo>,
    /// Inside `with`: bare value references are suppressed
    /// (probed); type references are not.
    pub suppress_values: bool,
    /// Rest-parameter collision names of enclosing functions
    /// (references to them are ambiguous; see `conflict`).
    pub rest_collided: Option<&'a HashSet<String>>,
}

/// Walk one surface expression collecting references.
pub(crate) fn collect_news(
    src: &str,
    pkg: &str,
    imports: &[String],
    expr: &Expr,
    ctx: NewCtx,
    scope: &ExprScope<'_>,
    surface: &mut Surface,
) {
    walk_expr(src, pkg, imports, expr, ctx, scope, surface);
}

#[allow(
    clippy::too_many_arguments,
    reason = "shared walk context (src/pkg/imports/ctx/scope) threaded explicitly"
)]
pub(crate) fn walk_expr(
    src: &str,
    pkg: &str,
    imports: &[String],
    expr: &Expr,
    ctx: NewCtx,
    scope: &ExprScope<'_>,
    surface: &mut Surface,
) {
    match &expr.kind {
        ExprKind::New { callee, args } => {
            crate::asdoc::negarg::neg_uint_new(pkg, imports, callee, args, ctx, scope, surface);
            classify_new_callee(src, pkg, imports, callee, ctx, scope, surface);
            for arg in args {
                walk_expr(src, pkg, imports, arg, ctx, scope, surface);
            }
        }
        ExprKind::Call { callee, args } => {
            walk_call(src, pkg, imports, callee, args, ctx, scope, surface);
        }
        ExprKind::Member { .. } => {
            crate::asdoc::member::member_chain(src, pkg, imports, expr, false, ctx, scope, surface);
        }
        ExprKind::Ident(name) => {
            root_ref(
                name,
                expr.span.offset,
                false,
                src,
                pkg,
                imports,
                ctx,
                scope,
                surface,
            );
        }
        ExprKind::As { value, ty }
        | ExprKind::Is { value, ty }
        | ExprKind::InstanceOf { value, ty } => {
            walk_expr(src, pkg, imports, value, ctx, scope, surface);
            crate::asdoc::member::cast_refs(src, pkg, imports, ty, ctx, surface);
        }
        ExprKind::Vector { ty, items } => {
            crate::asdoc::member::vector_arg_refs(src, pkg, imports, ty, ctx, surface);
            for item in items {
                walk_expr(src, pkg, imports, item, ctx, scope, surface);
            }
        }
        ExprKind::Function(fun) => {
            crate::asdoc::nested::walk_literal(src, pkg, imports, fun, ctx, scope, surface);
        }
        ExprKind::Array(items) | ExprKind::Paren(items) => {
            for item in items {
                walk_expr(src, pkg, imports, item, ctx, scope, surface);
            }
        }
        ExprKind::Object(pairs) => {
            for (_, value) in pairs {
                walk_expr(src, pkg, imports, value, ctx, scope, surface);
            }
        }
        ExprKind::Binary { left, right, .. } => {
            walk_expr(src, pkg, imports, left, ctx, scope, surface);
            walk_expr(src, pkg, imports, right, ctx, scope, surface);
        }
        ExprKind::Conditional {
            cond,
            then_branch,
            else_branch,
        } => {
            walk_expr(src, pkg, imports, cond, ctx, scope, surface);
            walk_expr(src, pkg, imports, then_branch, ctx, scope, surface);
            walk_expr(src, pkg, imports, else_branch, ctx, scope, surface);
        }
        ExprKind::Assign { op, target, value } => {
            crate::asdoc::negarg::neg_uint_assign(
                pkg, imports, target, value, *op, ctx, scope, surface,
            );
            walk_expr(src, pkg, imports, target, ctx, scope, surface);
            walk_expr(src, pkg, imports, value, ctx, scope, surface);
        }
        ExprKind::Unary { operand, .. }
        | ExprKind::Void(operand)
        | ExprKind::Delete(operand)
        | ExprKind::Box(operand)
        | ExprKind::ToObject(operand) => {
            walk_expr(src, pkg, imports, operand, ctx, scope, surface);
        }
        ExprKind::Coerce { expr, .. } => {
            walk_expr(src, pkg, imports, expr, ctx, scope, surface);
        }
        ExprKind::Xml { parts, .. } => {
            for part in parts {
                if let XmlPart::Expr(inner) = part {
                    walk_expr(src, pkg, imports, inner, ctx, scope, surface);
                }
            }
        }
        ExprKind::Qualified(q) => {
            if let Some(computed) = &q.computed {
                walk_expr(src, pkg, imports, computed, ctx, scope, surface);
            }
        }
        _ => {}
    }
}

pub(crate) fn param_init_ref(stage: RefStage, offset: usize) -> SurfaceRef {
    let mut reference = SurfaceRef::new(
        stage,
        Vec::new(),
        vec![(offset, PARAM_INIT_MSG.to_string())],
    );
    reference.unconditional = true;
    reference
}

#[allow(
    clippy::too_many_arguments,
    reason = "shared walk context (src/pkg/imports/ctx/scope) threaded explicitly"
)]
fn classify_new_callee(
    src: &str,
    pkg: &str,
    imports: &[String],
    callee: &Expr,
    ctx: NewCtx,
    scope: &ExprScope<'_>,
    surface: &mut Surface,
) {
    // `new Vector.<T>(…)` — callee is a templatized member.
    if let ExprKind::Member { base, selector } = &callee.kind
        && let SelectorKind::ApplyType(args) = &selector.kind
    {
        let base_text = src
            .get(base.span.offset..base.span.end())
            .unwrap_or_default()
            .trim();
        let anchor = base.span.offset + leaf_of(base_text).1;
        for arg in args {
            crate::asdoc::member::vector_arg_refs_at(
                src, pkg, imports, arg, ctx, anchor, false, surface,
            );
        }
        if let NewCtx::ParamDefault { stage, .. } = ctx {
            surface.refs.push(param_init_ref(stage, anchor));
        }
        return;
    }
    let text = src
        .get(callee.span.offset..callee.span.end())
        .unwrap_or_default()
        .trim();
    let start = callee.span.offset;
    if is_ident(text) {
        let bound = scope.locals.contains(text)
            || scope
                .class
                .is_some_and(|class| class.members.contains(text));
        if bound || BUILTINS.contains(&text) || VALUE_BUILTINS.contains(&text) {
            if let NewCtx::ParamDefault { stage, .. } = ctx {
                surface.refs.push(param_init_ref(stage, start));
            }
            return;
        }
        let mut reference = SurfaceRef::new(
            ctx.stage(),
            candidates_for(pkg, imports, text),
            vec![(
                start,
                format!("Call to a possibly undefined method {text}."),
            )],
        );
        reference.repeat = ctx.repeat();
        surface.refs.push(reference);
        if let NewCtx::ParamDefault { stage, .. } = ctx {
            surface.refs.push(param_init_ref(stage, start));
        }
        return;
    }
    // Dotted callee (`other.Thing`): resolved only when the full
    // dotted name is a loaded type, or the first segment is a
    // bound type name (probed); otherwise Access at the first
    // segment. Dotted expression references never pull units.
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
    let mut candidates = vec![segments.join(".")];
    for candidate in candidates_for(pkg, imports, first) {
        if !candidates.contains(&candidate) {
            candidates.push(candidate);
        }
    }
    let mut reference = SurfaceRef::new(
        ctx.stage(),
        candidates,
        vec![(start, format!("Access of undefined property {first}."))],
    );
    reference.allow_file = false;
    reference.repeat = ctx.repeat();
    surface.refs.push(reference);
    if let NewCtx::ParamDefault { stage, .. } = ctx {
        surface.refs.push(param_init_ref(stage, start + leaf_off));
    }
}

/// `kWarning_BadArrayCast` / `kWarning_BadDateCast`: a non-`new`
/// call whose resolved callee leaf is `Array` or `Date`
/// (`LintEvaluator.java:317-326`). The reference keys on
/// `node.ref.name` only — shadowing locals, parameters, fields
/// and members all warn (probed); the warning position is the
/// call node position, i.e. the callee leaf. Parenthesized or
/// computed callees do not warn (their ref does not resolve to
/// the builtin name; probed). Other call warnings (`XML`,
/// `Boolean()`, `Number("")`) are default-disabled in the
/// reference config (`CompilerConfiguration.java:2344,2575,
/// 2595,2995,3079`), so only these two are emitted.
pub(crate) fn cast_call_warning(src: &str, callee: &Expr, surface: &mut Surface) {
    let (name, offset) = match &callee.kind {
        ExprKind::Ident(name) => (name.as_str(), callee.span.offset),
        ExprKind::Member { selector, .. } => match &selector.kind {
            SelectorKind::Name(name) => (
                name.as_str(),
                crate::asdoc::chain::name_offset(src, selector, name),
            ),
            _ => return,
        },
        _ => return,
    };
    let msg = match name {
        "Array" => crate::asdoc::lint::BAD_ARRAY_CAST_MSG,
        "Date" => crate::asdoc::lint::BAD_DATE_CAST_MSG,
        _ => return,
    };
    surface.warnings.push((offset, msg.to_string()));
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

#[allow(
    clippy::too_many_arguments,
    reason = "shared walk context (src/pkg/imports/ctx/scope) threaded explicitly"
)]
fn walk_call(
    src: &str,
    pkg: &str,
    imports: &[String],
    callee: &Expr,
    args: &[Expr],
    ctx: NewCtx,
    scope: &ExprScope<'_>,
    surface: &mut Surface,
) {
    // A bare `trace(…)` call is replaced by a positionless
    // empty statement under the default `omitTrace`
    // (`NodeFactory.java:274-283`), so its arguments are
    // never evaluated (no diagnostics/warnings inside).
    if crate::asdoc::javapos::is_bare_trace(callee) {
        return;
    }
    crate::asdoc::negarg::neg_uint_call(pkg, imports, callee, args, ctx, scope, surface);
    cast_call_warning(src, callee, surface);
    match &callee.kind {
        ExprKind::Ident(name) => {
            root_ref(
                name,
                callee.span.offset,
                true,
                src,
                pkg,
                imports,
                ctx,
                scope,
                surface,
            );
        }
        ExprKind::Member { .. } => {
            crate::asdoc::member::member_chain(
                src, pkg, imports, callee, true, ctx, scope, surface,
            );
        }
        _ => walk_expr(src, pkg, imports, callee, ctx, scope, surface),
    }
    for arg in args {
        walk_expr(src, pkg, imports, arg, ctx, scope, surface);
    }
}
