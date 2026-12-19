//! Recording of deferred `NegativeUintLiteral` candidates
//! during expression walking (see `lint`): assignment and
//! call/new argument sites whose target or parameter types
//! are resolved later, at the stage gate, against the parsed
//! documents (`negresolve`). Typed locals warn immediately.

use asc_frontend::ast::{AssignOp, Expr, ExprKind, SelectorKind};

use crate::asdoc::news::ExprScope;
use crate::asdoc::resolve::candidates_for;
use crate::asdoc::surface::{
    NegUintCallee, NegUintCandidate, NegUintKind, NegUintReceiver, NewCtx, Surface,
};

/// Flatten a pure member chain (`a.b.c`) into its root
/// expression and selector names; `None` for computed or
/// non-name selectors.
fn flatten_member(expr: &Expr) -> Option<(&Expr, Vec<String>)> {
    let mut segments = Vec::new();
    let mut current = expr;
    while let ExprKind::Member { base, selector } = &current.kind {
        match &selector.kind {
            SelectorKind::Name(name) => segments.push(name.to_string()),
            _ => return None,
        }
        current = base;
    }
    segments.reverse();
    Some((current, segments))
}

/// Receiver descriptor for a deferred negative-uint check:
/// `this`/`super` roots use the enclosing class, typed locals
/// and typed own-class fields use their declared type
/// candidates, and other roots are treated as type-name paths
/// (candidates plus joined prefixes, mirroring `chain_root`).
fn neg_starts(
    pkg: &str,
    imports: &[String],
    scope: &ExprScope<'_>,
    root: &Expr,
    segments: &[String],
) -> Option<NegUintReceiver> {
    let receiver = |starts, super_owner| NegUintReceiver {
        starts,
        super_owner,
        segments: segments.to_vec(),
    };
    match &root.kind {
        ExprKind::This => scope
            .class
            .map(|class| receiver(vec![(class.owner.clone(), 0)], None)),
        ExprKind::Super => scope
            .class
            .map(|class| receiver(Vec::new(), Some(class.owner.clone()))),
        ExprKind::Ident(name) => {
            if let Some(ty) = scope.local_types.get(name.as_str()) {
                let starts = crate::asdoc::chain::typed_candidates(pkg, imports, ty)
                    .into_iter()
                    .map(|c| (c, 0))
                    .collect();
                return Some(receiver(starts, None));
            }
            if scope.locals.contains(name.as_str()) {
                return None;
            }
            if let Some(class) = scope.class {
                if let Some(ty) = class.member_types.get(name.as_str()) {
                    let starts = crate::asdoc::chain::typed_candidates(pkg, imports, ty)
                        .into_iter()
                        .map(|c| (c, 0))
                        .collect();
                    return Some(receiver(starts, None));
                }
                if class.members.contains(name.as_str()) {
                    return None;
                }
            }
            let mut starts: Vec<(String, usize)> = candidates_for(pkg, imports, name)
                .into_iter()
                .map(|c| (c, 0))
                .collect();
            let mut all = vec![name.to_string()];
            all.extend(segments.iter().cloned());
            for k in 2..all.len() {
                starts.push((all[..k].join("."), k - 1));
            }
            Some(receiver(starts, None))
        }
        _ => None,
    }
}

/// Record the assignment form of `NegativeUintLiteral`
/// (`LintEvaluator.java:767-772`): a plain `=` whose value is
/// a direct negative literal. Typed locals warn immediately
/// (at the target); other targets defer to stage resolution.
/// Compound assignments do not warn (probed). Parameter
/// defaults are excluded (their own checks report there).
#[allow(
    clippy::too_many_arguments,
    reason = "shared walk context (pkg/imports/expr/ctx/scope) threaded explicitly"
)]
pub(crate) fn neg_uint_assign(
    pkg: &str,
    imports: &[String],
    target: &Expr,
    value: &Expr,
    op: AssignOp,
    ctx: NewCtx,
    scope: &ExprScope<'_>,
    surface: &mut Surface,
) {
    if op != AssignOp::Eq
        || matches!(ctx, NewCtx::ParamDefault { .. })
        || crate::asdoc::lint::negative_literal(value).is_none()
    {
        return;
    }
    match &target.kind {
        ExprKind::Ident(name) => {
            if let Some(ty) = scope.local_types.get(name.as_str()) {
                if crate::asdoc::lint::is_uint_token(ty) {
                    surface.warnings.push((
                        target.span.offset,
                        crate::asdoc::lint::NEG_UINT_MSG.to_string(),
                    ));
                }
                return;
            }
            if scope.locals.contains(name.as_str()) {
                return;
            }
            if let Some(class) = scope.class {
                surface.neg_uint.push(NegUintCandidate {
                    offset: target.span.offset,
                    kind: NegUintKind::Assign(NegUintReceiver {
                        starts: vec![(class.owner.clone(), 0)],
                        super_owner: None,
                        segments: vec![name.to_string()],
                    }),
                });
            } else {
                surface.neg_uint.push(NegUintCandidate {
                    offset: target.span.offset,
                    kind: NegUintKind::AssignPkg(
                        candidates_for(pkg, imports, name),
                        name.to_string(),
                    ),
                });
            }
        }
        ExprKind::Member { .. } => {
            let Some((root, segments)) = flatten_member(target) else {
                return;
            };
            if let Some(receiver) = neg_starts(pkg, imports, scope, root, &segments) {
                surface.neg_uint.push(NegUintCandidate {
                    offset: target.span.offset,
                    kind: NegUintKind::Assign(receiver),
                });
            }
        }
        _ => {}
    }
}

/// Record argument forms of `NegativeUintLiteral`
/// (`LintEvaluator.java:1310-1312`): direct negative-literal
/// arguments whose callee parameter type resolves to `uint`
/// at the stage gate. Conversion calls such as `uint(-1)`
/// resolve to no parsed signature and stay silent (probed).
#[allow(
    clippy::too_many_arguments,
    reason = "shared walk context (pkg/imports/expr/ctx/scope) threaded explicitly"
)]
pub(crate) fn neg_uint_call(
    pkg: &str,
    imports: &[String],
    callee: &Expr,
    args: &[Expr],
    ctx: NewCtx,
    scope: &ExprScope<'_>,
    surface: &mut Surface,
) {
    if matches!(ctx, NewCtx::ParamDefault { .. }) {
        return;
    }
    // In field initializers `this` has static type Class in
    // the reference (probed error there suppresses lint), so
    // own-class call candidates are not recorded there.
    let own_class_call = matches!(ctx, NewCtx::FieldInit)
        && match &callee.kind {
            ExprKind::Ident(_) => scope.class.is_some(),
            ExprKind::Member { .. } => {
                flatten_member(callee).is_some_and(|(root, _)| matches!(root.kind, ExprKind::This))
            }
            _ => false,
        };
    if own_class_call {
        return;
    }
    for (index, arg) in args.iter().enumerate() {
        let Some(offset) = crate::asdoc::lint::negative_literal(arg) else {
            continue;
        };
        let descriptor = match &callee.kind {
            ExprKind::Ident(name) if !scope.locals.contains(name.as_str()) => NegUintCallee::Bare {
                owner: scope.class.map(|class| class.owner.clone()),
                candidates: candidates_for(pkg, imports, name),
                name: name.to_string(),
            },
            ExprKind::Member { .. } => {
                let Some((root, segments)) = flatten_member(callee) else {
                    continue;
                };
                let Some(receiver) = neg_starts(pkg, imports, scope, root, &segments) else {
                    continue;
                };
                NegUintCallee::Receiver(receiver)
            }
            _ => continue,
        };
        surface.neg_uint.push(NegUintCandidate {
            offset,
            kind: NegUintKind::Arg(descriptor, index),
        });
    }
}

/// Record constructor-argument forms of `NegativeUintLiteral`
/// for `new Type(...)` callees spelled as plain or dotted
/// type names.
#[allow(
    clippy::too_many_arguments,
    reason = "shared walk context (pkg/imports/expr/ctx/scope) threaded explicitly"
)]
pub(crate) fn neg_uint_new(
    pkg: &str,
    imports: &[String],
    callee: &Expr,
    args: &[Expr],
    ctx: NewCtx,
    scope: &ExprScope<'_>,
    surface: &mut Surface,
) {
    if matches!(ctx, NewCtx::ParamDefault { .. }) {
        return;
    }
    for (index, arg) in args.iter().enumerate() {
        let Some(offset) = crate::asdoc::lint::negative_literal(arg) else {
            continue;
        };
        let candidates = match &callee.kind {
            ExprKind::Ident(name) if !scope.locals.contains(name.as_str()) => {
                candidates_for(pkg, imports, name)
            }
            ExprKind::Member { .. } => {
                let Some((root, segments)) = flatten_member(callee) else {
                    continue;
                };
                let ExprKind::Ident(name) = &root.kind else {
                    continue;
                };
                if scope.locals.contains(name.as_str()) {
                    continue;
                }
                let mut all = vec![name.to_string()];
                all.extend(segments);
                candidates_for(pkg, imports, &all.join("."))
            }
            _ => continue,
        };
        surface.neg_uint.push(NegUintCandidate {
            offset,
            kind: NegUintKind::Arg(NegUintCallee::Ctor(candidates), index),
        });
    }
}
