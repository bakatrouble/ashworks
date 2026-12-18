//! Chain-root dispatch for member checks: determines the
//! receiver type of a flattened member chain (typed locals
//! and fields, type names, literals, `new`, casts, call
//! results) and emits the member-check reference. Receiver
//! shapes probed against the binary SDK (see `builtins.rs`
//! for the checked/unchecked boundary).

use asc_frontend::ast::{Expr, ExprKind, Selector};

use crate::asdoc::news::{ExprScope, param_init_ref, walk_expr};
use crate::asdoc::resolve::candidates_for;
use crate::asdoc::surface::{MemberCheck, MemberRoot, NewCtx, Surface, SurfaceRef, VALUE_BUILTINS};

/// One peeled selector, innermost first.
#[derive(Clone, Debug)]
pub(crate) struct Sel {
    pub name: String,
    pub offset: usize,
    pub called: bool,
}

/// Byte offset of a selector name within its span text.
pub(crate) fn name_offset(src: &str, selector: &Selector, name: &str) -> usize {
    let window = src
        .get(selector.span.offset..selector.span.end())
        .unwrap_or_default();
    window
        .find(name)
        .map_or(selector.span.offset + 1, |pos| selector.span.offset + pos)
}

pub(crate) fn typed_candidates(pkg: &str, imports: &[String], ty: &str) -> Vec<String> {
    let mut candidates = candidates_for(pkg, imports, ty);
    if !ty.contains(['.', ':', '<']) && !candidates.iter().any(|c| c == ty) {
        candidates.push(ty.to_string());
    }
    candidates
}

/// Push one member-check reference; parameter defaults add
/// the paired parameter-initializer diagnostic at the
/// outermost selector (probed).
#[allow(
    clippy::too_many_arguments,
    reason = "shared walk context (src/pkg/imports/ctx/scope) threaded explicitly"
)]
pub(crate) fn push_member_check(
    surface: &mut Surface,
    ctx: NewCtx,
    root: MemberRoot,
    chain: &[Sel],
    fallback: Vec<(usize, String)>,
    allow_file: bool,
) {
    let candidates = match &root {
        MemberRoot::Typed(candidates)
        | MemberRoot::FunctionCall(candidates)
        | MemberRoot::TypeName(_, candidates) => candidates.clone(),
        MemberRoot::This(_) => Vec::new(),
    };
    let mut reference = SurfaceRef::new(ctx.stage(), candidates, fallback);
    reference.allow_file = allow_file;
    reference.member_check = Some(MemberCheck {
        root,
        chain: chain
            .iter()
            .map(|sel| (sel.name.clone(), sel.offset, sel.called))
            .collect(),
        display_class: matches!(ctx, NewCtx::FieldInit),
    });
    reference.repeat = ctx.repeat();
    surface.refs.push(reference);
    if let NewCtx::ParamDefault { stage, .. } = ctx
        && let Some(last) = chain.last()
    {
        surface.refs.push(param_init_ref(stage, last.offset));
    }
}

pub(crate) fn plain_call_diag(surface: &mut Surface, ctx: NewCtx, name: &str, offset: usize) {
    crate::asdoc::rootref::plain_call_ref(surface, ctx, name, offset);
}

/// Dispatch a peeled chain on its root expression.
#[allow(
    clippy::too_many_arguments,
    reason = "shared walk context (src/pkg/imports/ctx/scope) threaded explicitly"
)]
pub(crate) fn chain_root(
    src: &str,
    pkg: &str,
    imports: &[String],
    root: &Expr,
    chain: &[Sel],
    ctx: NewCtx,
    scope: &ExprScope<'_>,
    surface: &mut Surface,
) {
    match &root.kind {
        ExprKind::This => {
            if let Some(class) = scope.class {
                push_member_check(
                    surface,
                    ctx,
                    MemberRoot::This(class.owner.clone()),
                    chain,
                    Vec::new(),
                    true,
                );
            }
        }
        ExprKind::Super => {}
        ExprKind::Ident(name) => ident_root(pkg, imports, root, name, chain, ctx, scope, surface),
        ExprKind::Str(_) => push_typed(surface, ctx, chain, vec!["String".to_string()]),
        ExprKind::Number(text) => push_typed(
            surface,
            ctx,
            chain,
            vec![if is_float_literal(text) {
                "Number".to_string()
            } else {
                "int".to_string()
            }],
        ),
        ExprKind::Bool(_) => push_typed(surface, ctx, chain, vec!["Boolean".to_string()]),
        ExprKind::Null => push_typed(surface, ctx, chain, vec!["Null".to_string()]),
        ExprKind::Regex { .. } => push_typed(surface, ctx, chain, vec!["RegExp".to_string()]),
        ExprKind::Xml { is_list, .. } => {
            walk_expr(src, pkg, imports, root, ctx, scope, surface);
            push_typed(
                surface,
                ctx,
                chain,
                vec![if *is_list {
                    "XMLList".to_string()
                } else {
                    "XML".to_string()
                }],
            );
        }
        ExprKind::Array(items) => {
            for item in items {
                walk_expr(src, pkg, imports, item, ctx, scope, surface);
            }
            push_typed(surface, ctx, chain, vec!["Array".to_string()]);
        }
        ExprKind::Object(pairs) => {
            for (_, value) in pairs {
                walk_expr(src, pkg, imports, value, ctx, scope, surface);
            }
            push_typed(surface, ctx, chain, vec!["Object".to_string()]);
        }
        ExprKind::Vector { ty, items } => {
            crate::asdoc::member::vector_arg_refs(src, pkg, imports, ty, ctx, surface);
            for item in items {
                walk_expr(src, pkg, imports, item, ctx, scope, surface);
            }
            push_typed(surface, ctx, chain, vec![ty.qualified()]);
        }
        ExprKind::Function(_) => {
            walk_expr(src, pkg, imports, root, ctx, scope, surface);
            push_typed(surface, ctx, chain, vec!["Function".to_string()]);
        }
        ExprKind::New { callee, args } => {
            crate::asdoc::callroot::new_root(
                src, pkg, imports, callee, args, chain, ctx, scope, surface,
            );
        }
        ExprKind::As { value, ty } => {
            walk_expr(src, pkg, imports, value, ctx, scope, surface);
            crate::asdoc::member::cast_refs(src, pkg, imports, ty, ctx, surface);
            push_member_check(
                surface,
                ctx,
                MemberRoot::Typed(typed_candidates(pkg, imports, &ty.qualified())),
                chain,
                Vec::new(),
                true,
            );
        }
        ExprKind::Is { value, ty } | ExprKind::InstanceOf { value, ty } => {
            walk_expr(src, pkg, imports, value, ctx, scope, surface);
            crate::asdoc::member::cast_refs(src, pkg, imports, ty, ctx, surface);
            push_typed(surface, ctx, chain, vec!["Boolean".to_string()]);
        }
        _ => walk_expr(src, pkg, imports, root, ctx, scope, surface),
    }
}

pub(crate) fn push_typed(
    surface: &mut Surface,
    ctx: NewCtx,
    chain: &[Sel],
    candidates: Vec<String>,
) {
    push_member_check(
        surface,
        ctx,
        MemberRoot::Typed(candidates),
        chain,
        Vec::new(),
        true,
    );
}

fn is_float_literal(text: &str) -> bool {
    let text = text.trim();
    text.contains('.') || text.contains('e') || text.contains('E')
}

#[allow(
    clippy::too_many_arguments,
    reason = "shared walk context (src/pkg/imports/ctx/scope) threaded explicitly"
)]
fn ident_root(
    pkg: &str,
    imports: &[String],
    root: &Expr,
    name: &str,
    chain: &[Sel],
    ctx: NewCtx,
    scope: &ExprScope<'_>,
    surface: &mut Surface,
) {
    if scope
        .rest_collided
        .is_some_and(|collided| collided.contains(name))
    {
        crate::asdoc::conflict::ambig_ref(surface, name, root.span.offset);
        return;
    }
    if let Some(ty) = scope.local_types.get(name) {
        push_typed(surface, ctx, chain, typed_candidates(pkg, imports, ty));
        return;
    }
    if scope.locals.contains(name) || scope.suppress_values {
        return;
    }
    if VALUE_BUILTINS.contains(&name) {
        if matches!(name, "NaN" | "Infinity") {
            push_typed(surface, ctx, chain, vec!["Number".to_string()]);
        }
        return;
    }
    if let Some(class) = scope.class
        && class.members.contains(name)
    {
        if let Some(ty) = class.member_types.get(name) {
            push_typed(surface, ctx, chain, typed_candidates(pkg, imports, ty));
        }
        return;
    }
    let simple_candidates = candidates_for(pkg, imports, name);
    let mut candidates = simple_candidates.clone();
    let mut segments: Vec<&str> = vec![name];
    for sel in chain {
        if !sel.name.is_empty() {
            segments.push(&sel.name);
        }
    }
    for k in 2..=segments.len() {
        let joined = segments[..k].join(".");
        if !candidates.contains(&joined) {
            candidates.push(joined);
        }
    }
    let mut reference = SurfaceRef::new(
        ctx.stage(),
        candidates,
        vec![(
            root.span.offset,
            format!("Access of undefined property {name}."),
        )],
    );
    reference.member_check = Some(MemberCheck {
        root: MemberRoot::TypeName(name.to_string(), simple_candidates),
        chain: chain
            .iter()
            .map(|sel| (sel.name.clone(), sel.offset, sel.called))
            .collect(),
        display_class: matches!(ctx, NewCtx::FieldInit),
    });
    reference.repeat = ctx.repeat();
    surface.refs.push(reference);
    if let NewCtx::ParamDefault { stage, .. } = ctx
        && let Some(last) = chain.last()
    {
        surface.refs.push(param_init_ref(stage, last.offset));
    }
}
