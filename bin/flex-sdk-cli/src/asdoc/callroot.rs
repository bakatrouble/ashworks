//! Call-result and `new`-expression chain roots: receiver
//! types for `fn(args).chain` and `new C(args).chain`
//! (see `chain` for the other roots).

use asc_frontend::ast::{Expr, ExprKind, SelectorKind};

use crate::asdoc::chain::{Sel, plain_call_diag, push_member_check, push_typed, typed_candidates};
use crate::asdoc::news::{ExprScope, walk_expr};
use crate::asdoc::resolve::candidates_for;
use crate::asdoc::surface::{BUILTINS, MemberRoot, NewCtx, Surface, VALUE_BUILTINS, leaf_of};

/// Root `new C(args).chain`: receiver type is the constructed
/// type (probed: `new String("x").nosuch` reports at `String`).
#[expect(
    clippy::too_many_arguments,
    reason = "shared walk context (src/pkg/imports/ctx/scope) threaded explicitly"
)]
pub(crate) fn new_root(
    src: &str,
    pkg: &str,
    imports: &[String],
    callee: &Expr,
    args: &[Expr],
    chain: &[Sel],
    ctx: NewCtx,
    scope: &ExprScope<'_>,
    surface: &mut Surface,
) {
    for arg in args {
        walk_expr(src, pkg, imports, arg, ctx, scope, surface);
    }
    // `new Vector.<T>(…)`.
    if let ExprKind::Member { base, selector } = &callee.kind
        && let SelectorKind::ApplyType(type_args) = &selector.kind
    {
        let base_text = src
            .get(base.span.offset..base.span.end())
            .unwrap_or_default()
            .trim();
        let anchor = base.span.offset + leaf_of(base_text).1;
        for ty in type_args {
            crate::asdoc::member::vector_arg_refs_at(
                src, pkg, imports, ty, ctx, anchor, false, surface,
            );
        }
        // The constructed value's type is the ABC
        // `Vector$<elem>` class (dynamic), unlike a
        // `Vector.<T>`-typed receiver (probed:
        // `new Vector.<String>().nosuch` is clean while a
        // typed parameter reports) — model it with the
        // `$object` template tables, unchecked.
        push_typed(
            surface,
            ctx,
            chain,
            vec![crate::asdoc::builtins::VECTOR_OBJECT_KEY.to_string()],
        );
        return;
    }
    if let ExprKind::Ident(name) = &callee.kind {
        if BUILTINS.contains(&name.as_str()) {
            push_typed(surface, ctx, chain, vec![name.to_string()]);
            return;
        }
        if scope.locals.contains(name.as_str()) || scope.suppress_values {
            return;
        }
        if let Some(class) = scope.class
            && class.members.contains(name.as_str())
        {
            return;
        }
        push_member_check(
            surface,
            ctx,
            MemberRoot::Typed(typed_candidates(pkg, imports, name)),
            chain,
            vec![(
                callee.span.offset,
                format!("Call to a possibly undefined method {name}."),
            )],
            true,
        );
        return;
    }
    // Dotted callee: resolves only when already loaded
    // (probed); never pulls units.
    let text = src
        .get(callee.span.offset..callee.span.end())
        .unwrap_or_default()
        .trim();
    let segments: Vec<&str> = text.split('.').map(str::trim).collect();
    if segments.len() >= 2 && segments.iter().all(|seg| is_ident(seg)) && !text.contains("::") {
        let first = segments[0];
        if BUILTINS.contains(&first) {
            return;
        }
        push_member_check(
            surface,
            ctx,
            MemberRoot::Typed(vec![segments.join(".")]),
            chain,
            vec![(
                callee.span.offset,
                format!("Access of undefined property {first}."),
            )],
            false,
        );
        return;
    }
    walk_expr(src, pkg, imports, callee, ctx, scope, surface);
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

/// Root is a call result (`fn(args).chain`): receiver type
/// from the callee's declared return type where statically
/// known (own methods, package functions, builtin globals
/// and type conversions); otherwise the chain stops.
#[expect(
    clippy::too_many_arguments,
    reason = "shared walk context (src/pkg/imports/ctx/scope) threaded explicitly"
)]
pub(crate) fn call_result_root(
    src: &str,
    pkg: &str,
    imports: &[String],
    callee: &Expr,
    chain: &[Sel],
    ctx: NewCtx,
    scope: &ExprScope<'_>,
    surface: &mut Surface,
) {
    match &callee.kind {
        ExprKind::Ident(name) => {
            ident_call_root(pkg, imports, callee, name, chain, ctx, scope, surface);
        }
        ExprKind::As { ty, .. } => {
            walk_expr(src, pkg, imports, callee, ctx, scope, surface);
            push_member_check(
                surface,
                ctx,
                MemberRoot::Typed(typed_candidates(pkg, imports, &ty.qualified())),
                chain,
                Vec::new(),
                true,
            );
        }
        ExprKind::Is { .. } | ExprKind::InstanceOf { .. } => {
            walk_expr(src, pkg, imports, callee, ctx, scope, surface);
            push_typed(surface, ctx, chain, vec!["Boolean".to_string()]);
        }
        ExprKind::Function(_) => {
            walk_expr(src, pkg, imports, callee, ctx, scope, surface);
            push_typed(surface, ctx, chain, vec!["Function".to_string()]);
        }
        _ => walk_expr(src, pkg, imports, callee, ctx, scope, surface),
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "shared walk context (src/pkg/imports/ctx/scope) threaded explicitly"
)]
fn ident_call_root(
    pkg: &str,
    imports: &[String],
    callee: &Expr,
    name: &str,
    chain: &[Sel],
    ctx: NewCtx,
    scope: &ExprScope<'_>,
    surface: &mut Surface,
) {
    let offset = callee.span.offset;
    if scope.suppress_values {
        return;
    }
    if let Some(class) = scope.class
        && let Some(ret) = class.method_returns.get(name)
    {
        push_member_check(
            surface,
            ctx,
            MemberRoot::Typed(typed_candidates(pkg, imports, ret)),
            chain,
            Vec::new(),
            true,
        );
        return;
    }
    if VALUE_BUILTINS.contains(&name) {
        if let Some(ret) = global_return(name) {
            push_typed(surface, ctx, chain, vec![ret.to_string()]);
        }
        return;
    }
    if BUILTINS.contains(&name) {
        // Type-conversion call (`String(x)`); `Date()` does
        // not advance (probed: `Date().nosuch` is clean).
        if name != "Date" {
            push_typed(surface, ctx, chain, vec![name.to_string()]);
        }
        return;
    }
    if scope.locals.contains(name) {
        match scope.local_types.get(name).map(String::as_str) {
            None | Some("Function" | "Class" | "*") => return,
            Some(_) => plain_call_diag(surface, ctx, name, offset),
        }
        return;
    }
    if let Some(class) = scope.class
        && class.members.contains(name)
    {
        match class.member_types.get(name).map(String::as_str) {
            None | Some("Function" | "Class" | "*") => return,
            Some(_) => plain_call_diag(surface, ctx, name, offset),
        }
        return;
    }
    push_member_check(
        surface,
        ctx,
        MemberRoot::FunctionCall(candidates_for(pkg, imports, name)),
        chain,
        vec![(
            offset,
            format!("Call to a possibly undefined method {name}."),
        )],
        true,
    );
}

/// Declared return type of a global conversion function.
fn global_return(name: &str) -> Option<&'static str> {
    match name {
        "parseInt" | "parseFloat" => Some("Number"),
        "isNaN" | "isFinite" => Some("Boolean"),
        "decodeURI" | "encodeURI" | "decodeURIComponent" | "encodeURIComponent" | "escape"
        | "unescape" => Some("String"),
        _ => None,
    }
}
