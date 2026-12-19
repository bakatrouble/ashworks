//! Control-flow statement walking for function bodies:
//! loops, `for-in`/`for each`, switch, try/catch, with, and
//! labels (split out of `precollect` for file size).

use asc_frontend::ast::{
    Case, Expr, ExprKind, ForInBinding, ForInit, SelectorKind, Stmt, StmtKind,
};

use crate::asdoc::body::{walk_expr, walk_stmt, walk_stmts, walk_var};
use crate::asdoc::news::ExprScope;
use crate::asdoc::precollect::WalkState;
use crate::asdoc::surface::{RefStage, Surface, SurfaceRef};

#[allow(
    clippy::too_many_arguments,
    reason = "shared walk context (src/pkg/imports/state) threaded explicitly"
)]
pub(crate) fn walk_control(
    src: &str,
    pkg: &str,
    imports: &[String],
    stmt: &Stmt,
    state: &WalkState<'_>,
    suppress_values: bool,
    surface: &mut Surface,
) {
    let scope = state.scope(suppress_values);
    match &stmt.kind {
        StmtKind::If {
            cond,
            then_branch,
            else_branch,
        } => {
            crate::asdoc::lint::assign_cond_warning(surface, cond);
            walk_expr(src, pkg, imports, cond, &scope, surface);
            walk_stmt(
                src,
                pkg,
                imports,
                then_branch,
                state,
                suppress_values,
                surface,
            );
            if let Some(other) = else_branch {
                walk_stmt(src, pkg, imports, other, state, suppress_values, surface);
            }
        }
        StmtKind::While { cond, body } => {
            walk_expr(src, pkg, imports, cond, &scope, surface);
            walk_stmt(src, pkg, imports, body, state, suppress_values, surface);
        }
        StmtKind::DoWhile { body, cond } => {
            walk_stmt(src, pkg, imports, body, state, suppress_values, surface);
            walk_expr(src, pkg, imports, cond, &scope, surface);
        }
        StmtKind::For {
            init,
            cond,
            step,
            body,
        } => {
            walk_for(
                src,
                pkg,
                imports,
                init.as_ref(),
                cond.as_ref(),
                step.as_ref(),
                body,
                state,
                &scope,
                suppress_values,
                surface,
            );
        }
        StmtKind::ForIn {
            each,
            binding,
            target,
            body,
        } => {
            walk_forin(src, pkg, imports, *each, binding, &scope, state, surface);
            walk_expr(src, pkg, imports, target, &scope, surface);
            walk_stmt(src, pkg, imports, body, state, suppress_values, surface);
        }
        StmtKind::Switch { scrutinee, cases } => {
            walk_switch(
                src,
                pkg,
                imports,
                scrutinee,
                cases,
                state,
                &scope,
                suppress_values,
                surface,
            );
        }
        _ => {}
    }
}

#[allow(
    clippy::too_many_arguments,
    reason = "shared walk context (src/pkg/imports/state/scope) threaded explicitly"
)]
fn walk_forin(
    src: &str,
    pkg: &str,
    imports: &[String],
    each: bool,
    binding: &ForInBinding,
    scope: &ExprScope<'_>,
    state: &WalkState<'_>,
    surface: &mut Surface,
) {
    match binding {
        ForInBinding::Var(var) => {
            walk_var(
                src,
                pkg,
                imports,
                var,
                scope,
                &state.declared,
                &state.slots,
                &state.catch_params,
                surface,
            );
            if !each && let Some(binding) = var.bindings.last() {
                let leaf = binding
                    .ty
                    .as_ref()
                    .map(|ty| ty_leaf(&ty.head()).to_string());
                forin_key_diag(surface, binding.span.offset, leaf.as_deref());
            }
        }
        ForInBinding::Expr(expr) => {
            walk_expr(src, pkg, imports, expr, scope, surface);
            if !each {
                match &expr.kind {
                    ExprKind::Ident(name) => {
                        let leaf_owned: Option<String> = {
                            let slots = state.slots.borrow();
                            slots
                                .get(name.as_str())
                                .and_then(|slot| slot.ty.as_deref())
                                .or_else(|| {
                                    scope.local_types.get(name.as_str()).map(String::as_str)
                                })
                                .map(|q| ty_leaf(q).to_string())
                        };
                        forin_key_diag(surface, expr.span.offset, leaf_owned.as_deref());
                    }
                    ExprKind::Member { selector, .. }
                        if let SelectorKind::Name(field) = &selector.kind =>
                    {
                        let leaf = scope
                            .class
                            .and_then(|class| class.member_types.get(field.as_str()))
                            .map(|q| ty_leaf(q));
                        forin_key_diag(surface, selector.span.offset + 1, leaf);
                    }
                    _ => {}
                }
            }
        }
    }
}

/// Loop-variable key coercion for `for (… in …)` (never
/// `for each`, whose values are untyped `*`): iteration keys
/// are `String` (`[[NextName]]` assignment,
/// `NodeFactory.java:610-616`), coerced to the loop variable's
/// declared/existing type (`Context.java:765-791`): silent
/// for `String`/`Object`/untyped targets, the bad-boolean
/// lint warning for `Boolean`
/// (`LintEvaluator.java:902,1323,1651`), unrelated-type error
/// otherwise. Positions are the loop-variable name (selector
/// name for member targets). Redeclared loop variables report
/// the definition conflict instead (Conflict-stage abort
/// suppresses this Body diagnostic, probed).
fn forin_key_diag(surface: &mut Surface, offset: usize, leaf: Option<&str>) {
    match leaf {
        None | Some("String" | "Object" | "*") => {}
        Some("Boolean") => surface.warnings.push((
            offset,
            "String used where a Boolean value was expected.  The expression will be type coerced to Boolean."
                .to_string(),
        )),
        Some(leaf) => {
            let mut reference = SurfaceRef::new(
                RefStage::Body,
                Vec::new(),
                vec![(
                    offset,
                    format!(
                        "Implicit coercion of a value of type String to an unrelated type {leaf}."
                    ),
                )],
            );
            reference.unconditional = true;
            surface.refs.push(reference);
        }
    }
}

fn ty_leaf(qualified: &str) -> &str {
    qualified
        .rsplit('.')
        .next()
        .unwrap_or(qualified)
        .trim_end_matches('?')
}

#[allow(
    clippy::too_many_arguments,
    reason = "shared walk context (src/pkg/imports/state/scope) threaded explicitly"
)]
fn walk_for(
    src: &str,
    pkg: &str,
    imports: &[String],
    init: Option<&ForInit>,
    cond: Option<&Expr>,
    step: Option<&Expr>,
    body: &Stmt,
    state: &WalkState<'_>,
    scope: &ExprScope<'_>,
    suppress_values: bool,
    surface: &mut Surface,
) {
    match init {
        Some(ForInit::Var(var)) => {
            walk_var(
                src,
                pkg,
                imports,
                var,
                scope,
                &state.declared,
                &state.slots,
                &state.catch_params,
                surface,
            );
        }
        Some(ForInit::Expr(expr)) => {
            walk_expr(src, pkg, imports, expr, scope, surface);
        }
        None => {}
    }
    if let Some(cond) = cond {
        walk_expr(src, pkg, imports, cond, scope, surface);
    }
    if let Some(step) = step {
        walk_expr(src, pkg, imports, step, scope, surface);
    }
    walk_stmt(src, pkg, imports, body, state, suppress_values, surface);
}

#[allow(
    clippy::too_many_arguments,
    reason = "shared walk context (src/pkg/imports/state/scope) threaded explicitly"
)]
fn walk_switch(
    src: &str,
    pkg: &str,
    imports: &[String],
    scrutinee: &Expr,
    cases: &[Case],
    state: &WalkState<'_>,
    scope: &ExprScope<'_>,
    suppress_values: bool,
    surface: &mut Surface,
) {
    walk_expr(src, pkg, imports, scrutinee, scope, surface);
    for case in cases {
        if let Some(value) = &case.value {
            walk_expr(src, pkg, imports, value, scope, surface);
        }
        walk_stmts(
            src,
            pkg,
            imports,
            &case.body,
            state,
            suppress_values,
            surface,
        );
    }
}
