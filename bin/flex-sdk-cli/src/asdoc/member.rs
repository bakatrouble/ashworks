//! Member-chain surface references (`a.b.c`, `this.b`,
//! `Type.b`, `f(x).b`, literals): flattens the chain through
//! member/call/paren wrappers into one member-check reference
//! for `select` to resolve against member tables (see
//! `chain` for root dispatch and `memberwalk` for walking),
//! or walks inner expressions when a descendant/filter/
//! qualified/apply-type selector breaks the chain.

use asc_frontend::ast::{Expr, ExprKind, SelectorKind, TypeExpression};

use crate::asdoc::callroot::call_result_root;
use crate::asdoc::chain::{Sel, chain_root, name_offset};
use crate::asdoc::news::{ExprScope, param_init_ref, walk_expr};
use crate::asdoc::resolve::candidates_for;
use crate::asdoc::surface::{BUILTINS, NewCtx, Surface, SurfaceRef, leaf_of};

/// Member chain root dispatch (see module docs).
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
    // Selectors that break flattening fall back to walking
    // the inner root and each selector expression.
    let mut scan_root: &Expr = expr;
    let mut broken = false;
    while let ExprKind::Member { base, selector } = &scan_root.kind {
        if !matches!(
            selector.kind,
            SelectorKind::Name(_) | SelectorKind::Computed(_)
        ) {
            broken = true;
        }
        scan_root = base;
    }
    if broken {
        legacy_chain(src, pkg, imports, expr, ctx, scope, surface);
        return;
    }
    // Flatten outermost-first through member/call/paren.
    let mut reversed: Vec<Sel> = Vec::new();
    let mut cur: &Expr = expr;
    let mut next_called = call_last;
    loop {
        match &cur.kind {
            ExprKind::Member { base, selector } => {
                match &selector.kind {
                    SelectorKind::Name(name) => {
                        reversed.push(Sel {
                            name: name.to_string(),
                            offset: name_offset(src, selector, name),
                            called: next_called,
                        });
                    }
                    SelectorKind::Computed(inner) => {
                        walk_expr(src, pkg, imports, inner, ctx, scope, surface);
                        reversed.push(Sel {
                            name: String::new(),
                            offset: selector.span.offset,
                            called: false,
                        });
                    }
                    _ => unreachable!("scan filtered breaking selectors"),
                }
                next_called = false;
                cur = base;
            }
            ExprKind::Paren(items) if items.len() == 1 => {
                cur = &items[0];
            }
            ExprKind::Call { callee, args } => {
                if !crate::asdoc::javapos::is_bare_trace(callee) {
                    crate::asdoc::news::cast_call_warning(src, callee, surface);
                    for arg in args {
                        walk_expr(src, pkg, imports, arg, ctx, scope, surface);
                    }
                }
                match &callee.kind {
                    ExprKind::Member { .. } | ExprKind::Paren(_) | ExprKind::Call { .. } => {
                        next_called = true;
                        cur = callee;
                    }
                    _ => {
                        reversed.reverse();
                        call_result_root(src, pkg, imports, callee, &reversed, ctx, scope, surface);
                        return;
                    }
                }
            }
            _ => break,
        }
    }
    reversed.reverse();
    chain_root(src, pkg, imports, cur, &reversed, ctx, scope, surface);
}

/// Legacy path for chains broken by descendant/filter/
/// qualified/apply-type selectors: walk the inner root and
/// every selector expression, with no member check.
#[allow(
    clippy::too_many_arguments,
    reason = "shared walk context (src/pkg/imports/ctx/scope) threaded explicitly"
)]
fn legacy_chain(
    src: &str,
    pkg: &str,
    imports: &[String],
    expr: &Expr,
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
    walk_expr(src, pkg, imports, root, ctx, scope, surface);
    let root_text = src
        .get(root.span.offset..root.span.end())
        .unwrap_or_default()
        .trim();
    let anchor = root.span.offset + leaf_of(root_text).1;
    for selector in &selectors {
        walk_selector(src, pkg, imports, selector, ctx, anchor, scope, surface);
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
