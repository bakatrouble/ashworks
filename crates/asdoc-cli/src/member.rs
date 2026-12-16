//! Member-chain surface references (`a.b.c`, `this.b`,
//! `Type.b`): emits one member-check reference per chain for
//! `select` to resolve against member tables, or walks inner
//! expressions when a computed/qualified/apply-type selector
//! breaks the chain.

use asc_frontend::ast::{Expr, ExprKind, SelectorKind, TypeExpression};

use crate::news::{ExprScope, param_init_ref, walk_expr};
use crate::resolve::candidates_for;
use crate::surface::{BUILTINS, MemberCheck, MemberRoot, NewCtx, Surface, SurfaceRef, leaf_of};

/// Member chain (`a.b.c`, `this.b`, `Type.b`): emits one
/// member-check reference for name selectors, or walks inner
/// expressions when a computed/qualified/apply-type selector
/// breaks the chain.
#[allow(
    clippy::too_many_arguments,
    reason = "shared walk context (src/pkg/imports/ctx/scope) threaded explicitly"
)]
pub(crate) fn member_chain(
    src: &str,
    pkg: &str,
    imports: &[String],
    expr: &Expr,
    call_last: bool,
    ctx: NewCtx,
    scope: &ExprScope<'_>,
    surface: &mut Surface,
) {
    let mut selectors: Vec<&asc_frontend::ast::Selector> = Vec::new();
    let mut root: &Expr = expr;
    while let ExprKind::Member { base, selector } = &root.kind {
        selectors.push(selector);
        root = base;
    }
    selectors.reverse();
    if selectors
        .iter()
        .any(|s| !matches!(s.kind, SelectorKind::Name(_)))
    {
        walk_expr(src, pkg, imports, root, ctx, scope, surface);
        let root_text = src
            .get(root.span.offset..root.span.end())
            .unwrap_or_default()
            .trim();
        let anchor = root.span.offset + leaf_of(root_text).1;
        for selector in &selectors {
            walk_selector(src, pkg, imports, selector, ctx, anchor, scope, surface);
        }
        return;
    }
    let chain: Vec<(String, usize)> = selectors
        .iter()
        .map(|selector| {
            let SelectorKind::Name(name) = &selector.kind else {
                unreachable!("checked above");
            };
            let window = src
                .get(selector.span.offset..selector.span.end())
                .unwrap_or_default();
            let offset = window
                .find(name.as_str())
                .map_or(selector.span.offset + 1, |pos| selector.span.offset + pos);
            (name.clone(), offset)
        })
        .collect();
    chain_root(
        src, pkg, imports, root, &chain, call_last, ctx, scope, surface,
    );
}

#[allow(
    clippy::too_many_arguments,
    reason = "shared walk context (src/pkg/imports/ctx/scope) threaded explicitly"
)]
fn chain_root(
    src: &str,
    pkg: &str,
    imports: &[String],
    root: &Expr,
    chain: &[(String, usize)],
    call_last: bool,
    ctx: NewCtx,
    scope: &ExprScope<'_>,
    surface: &mut Surface,
) {
    let _ = src;
    let push_check =
        |member_root: MemberRoot, fallback: Vec<(usize, String)>, surface: &mut Surface| {
            let mut reference = SurfaceRef::new(ctx.stage(), Vec::new(), fallback);
            reference.member_check = Some(MemberCheck {
                root: member_root,
                chain: chain.to_vec(),
                call_last,
                display_class: matches!(ctx, NewCtx::FieldInit),
            });
            reference.repeat = ctx.repeat();
            surface.refs.push(reference);
        };
    match &root.kind {
        ExprKind::This => {
            if let Some(class) = scope.class
                && !class.dynamic
            {
                push_check(MemberRoot::This(class.owner.clone()), Vec::new(), surface);
            }
        }
        ExprKind::Super => {}
        ExprKind::Ident(name) => {
            if let Some(ty) = scope.local_types.get(name) {
                push_check(
                    MemberRoot::Typed(candidates_for(pkg, imports, ty)),
                    Vec::new(),
                    surface,
                );
            } else if scope.locals.contains(name) || scope.suppress_values {
                // Dynamic receiver (untyped local / `with` scope).
            } else if let Some(class) = scope.class
                && class.members.contains(name)
            {
                if let Some(ty) = class.member_types.get(name) {
                    push_check(
                        MemberRoot::Typed(candidates_for(pkg, imports, ty)),
                        Vec::new(),
                        surface,
                    );
                }
            } else {
                let simple_candidates = candidates_for(pkg, imports, name);
                let mut candidates = simple_candidates.clone();
                let mut segments: Vec<&str> = vec![name.as_str()];
                for (member, _) in chain {
                    segments.push(member.as_str());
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
                    root: MemberRoot::TypeName(name.clone(), simple_candidates),
                    chain: chain.to_vec(),
                    call_last,
                    display_class: matches!(ctx, NewCtx::FieldInit),
                });
                reference.repeat = ctx.repeat();
                surface.refs.push(reference);
            }
        }
        _ => walk_expr(src, pkg, imports, root, ctx, scope, surface),
    }
}

#[allow(
    clippy::too_many_arguments,
    reason = "shared walk context (src/pkg/imports/ctx/scope) threaded explicitly"
)]
fn walk_selector(
    src: &str,
    pkg: &str,
    imports: &[String],
    selector: &asc_frontend::ast::Selector,
    ctx: NewCtx,
    anchor: usize,
    scope: &ExprScope<'_>,
    surface: &mut Surface,
) {
    match &selector.kind {
        SelectorKind::Computed(inner) => walk_expr(src, pkg, imports, inner, ctx, scope, surface),
        SelectorKind::Filter(exprs) => {
            for expr in exprs {
                walk_expr(src, pkg, imports, expr, ctx, scope, surface);
            }
        }
        SelectorKind::Descendants(inner) => {
            let inner_selector = asc_frontend::ast::Selector {
                kind: (**inner).clone(),
                span: selector.span,
            };
            walk_selector(
                src,
                pkg,
                imports,
                &inner_selector,
                ctx,
                anchor,
                scope,
                surface,
            );
        }
        SelectorKind::Qualified(q) => {
            if let Some(computed) = &q.computed {
                walk_expr(src, pkg, imports, computed, ctx, scope, surface);
            }
        }
        SelectorKind::ApplyType(args) => {
            for arg in args {
                vector_arg_refs_at(src, pkg, imports, arg, ctx, anchor, true, surface);
            }
        }
        SelectorKind::Name(_) => {}
    }
}

/// Cast type (`as`/`is`/`instanceof`) in expression position.
pub(crate) fn cast_refs(
    src: &str,
    pkg: &str,
    imports: &[String],
    ty: &TypeExpression,
    ctx: NewCtx,
    surface: &mut Surface,
) {
    let _ = src;
    let base = &ty.base;
    let simple = !base.contains('.') && !base.contains(':');
    if base != "*" && base != "void" && !(simple && BUILTINS.contains(&base.as_str())) {
        let (mut candidates, allow_file, shown) = if simple {
            (candidates_for(pkg, imports, base), true, base.clone())
        } else {
            let first = base
                .split(['.', ':'])
                .next()
                .unwrap_or_default()
                .to_string();
            let mut candidates = vec![base.replace("::", ".").replace(':', ".")];
            for candidate in candidates_for(pkg, imports, &first) {
                if !candidates.contains(&candidate) {
                    candidates.push(candidate);
                }
            }
            (candidates, false, first)
        };
        candidates.dedup();
        let mut reference = SurfaceRef::new(
            ctx.stage(),
            candidates,
            vec![(
                ty.span.offset,
                format!("Access of undefined property {shown}."),
            )],
        );
        reference.allow_file = allow_file;
        reference.repeat = ctx.repeat();
        surface.refs.push(reference);
    }
    if let NewCtx::ParamDefault { start, stage } = ctx {
        surface.refs.push(param_init_ref(stage, start));
    }
    let anchor = ty.span.offset + leaf_of(&ty.base).1;
    for arg in &ty.args {
        vector_arg_refs_at(src, pkg, imports, arg, ctx, anchor, false, surface);
    }
}

/// One `Vector.<T>` argument in expression position: `Access of
/// undefined property <leaf>.` anchored at the outermost type
/// (probed: `new Vector.<MissingElem>` reports at `Vector`);
/// declaration-position generics use `surface::type_refs`.
pub(crate) fn vector_arg_refs(
    src: &str,
    pkg: &str,
    imports: &[String],
    ty: &TypeExpression,
    ctx: NewCtx,
    surface: &mut Surface,
) {
    let anchor = ty.span.offset + leaf_of(&ty.base).1;
    vector_arg_refs_at(src, pkg, imports, ty, ctx, anchor, true, surface);
}

#[allow(
    clippy::too_many_arguments,
    reason = "shared walk context (src/pkg/imports/ctx) threaded explicitly"
)]
pub(crate) fn vector_arg_refs_at(
    src: &str,
    pkg: &str,
    imports: &[String],
    ty: &TypeExpression,
    ctx: NewCtx,
    anchor: usize,
    emit_param_init: bool,
    surface: &mut Surface,
) {
    let _ = src;
    let base = &ty.base;
    let simple = !base.contains('.') && !base.contains(':');
    if base != "*" && base != "void" && !(simple && BUILTINS.contains(&base.as_str())) {
        let (leaf, _) = leaf_of(base);
        let candidates = if simple {
            candidates_for(pkg, imports, base)
        } else {
            vec![base.replace("::", ".").replace(':', ".")]
        };
        let mut reference = SurfaceRef::new(
            ctx.stage(),
            candidates,
            vec![(anchor, format!("Access of undefined property {leaf}."))],
        );
        reference.allow_file = simple;
        reference.repeat = ctx.repeat();
        surface.refs.push(reference);
        if emit_param_init && let NewCtx::ParamDefault { stage, .. } = ctx {
            surface.refs.push(param_init_ref(stage, anchor));
        }
    }
    for arg in &ty.args {
        vector_arg_refs_at(
            src,
            pkg,
            imports,
            arg,
            ctx,
            anchor,
            emit_param_init,
            surface,
        );
    }
}
