//! Function-scope name precollection for body walking:
//! hoisted `var` bindings and nested function declarations
//! (catch parameters are scoped to their catch block instead).

use std::collections::{HashMap, HashSet};

use asc_frontend::ast::{Case, Expr, ForInBinding, ForInit, Stmt, VarDef};

use crate::body::{walk_expr, walk_stmt, walk_stmts, walk_var};
use crate::news::ExprScope;
use crate::surface::{ClassInfo, RefStage, Surface, SurfaceRef};

/// Function-scoped hoisted names: `var` bindings and nested
/// function declarations anywhere in the body (not descending
/// into nested function bodies). Catch parameters are excluded —
/// they are scoped to their catch block (probed).
pub(crate) fn precollect(
    stmts: &[Stmt],
    locals: &mut HashSet<String>,
    local_types: &mut HashMap<String, String>,
) {
    for stmt in stmts {
        match stmt {
            Stmt::Var(var) => collect_var(var, locals, local_types),
            Stmt::Function(fun) => {
                if let Some(name) = &fun.name {
                    locals.insert(name.clone());
                }
            }
            Stmt::Block(inner) => precollect(inner, locals, local_types),
            Stmt::If {
                then_branch,
                else_branch,
                ..
            } => {
                precollect_stmt(then_branch, locals, local_types);
                if let Some(other) = else_branch {
                    precollect_stmt(other, locals, local_types);
                }
            }
            Stmt::While { body, .. }
            | Stmt::DoWhile { body, .. }
            | Stmt::Labeled { body, .. }
            | Stmt::With { body, .. } => {
                precollect_stmt(body, locals, local_types);
            }
            Stmt::For { init, body, .. } => {
                if let Some(ForInit::Var(var)) = init {
                    collect_var(var, locals, local_types);
                }
                precollect_stmt(body, locals, local_types);
            }
            Stmt::ForIn { binding, body, .. } => {
                if let ForInBinding::Var(var) = binding {
                    collect_var(var, locals, local_types);
                }
                precollect_stmt(body, locals, local_types);
            }
            Stmt::Switch { cases, .. } => {
                for case in cases {
                    precollect(&case.body, locals, local_types);
                }
            }
            Stmt::Try {
                body,
                catches,
                finally,
                ..
            } => {
                precollect_stmt(body, locals, local_types);
                for catch in catches {
                    precollect_stmt(&catch.body, locals, local_types);
                }
                if let Some(fin) = finally {
                    precollect_stmt(fin, locals, local_types);
                }
            }
            _ => {}
        }
    }
}

fn precollect_stmt(
    stmt: &Stmt,
    locals: &mut HashSet<String>,
    local_types: &mut HashMap<String, String>,
) {
    precollect(std::slice::from_ref(stmt), locals, local_types);
}

fn collect_var(
    var: &VarDef,
    locals: &mut HashSet<String>,
    local_types: &mut HashMap<String, String>,
) {
    for binding in &var.bindings {
        locals.insert(binding.name.clone());
        if let Some(ty) = &binding.ty {
            local_types
                .entry(binding.name.clone())
                .or_insert_with(|| ty.qualified());
        }
    }
}

pub(crate) fn break_ref(
    src: &str,
    keyword: &str,
    label: Option<&str>,
    span_offset: usize,
    labels: &[String],
    surface: &mut Surface,
) {
    let Some(label) = label else {
        return;
    };
    if labels.iter().any(|known| known == label) {
        return;
    }
    // The reference caret sits at the label name (probed); the AST
    // span ends at the keyword, so locate the label from there.
    let offset = src[span_offset..]
        .find(label)
        .map_or(span_offset, |pos| span_offset + pos);
    surface.refs.push(SurfaceRef::new(
        RefStage::Body,
        Vec::new(),
        vec![(
            offset,
            format!("Target of {keyword} statement was not found."),
        )],
    ));
}

pub(crate) struct WalkState<'a> {
    pub(crate) locals: HashSet<String>,
    pub(crate) local_types: HashMap<String, String>,
    pub(crate) class: Option<&'a ClassInfo>,
    pub(crate) labels: Vec<String>,
    /// Function-scope `DuplicateVariableDef` tracking, shared
    /// across nested blocks of one function (see `lint`).
    pub(crate) declared: crate::lint::DeclaredMap,
    /// Declared return type token of the enclosing function
    /// (`NegativeUintLiteral` return checks).
    pub(crate) return_ty: Option<String>,
    /// Function-scope original slots for definition-conflict
    /// checks (parameters seed it; see `conflict`).
    pub(crate) slots:
        std::rc::Rc<std::cell::RefCell<HashMap<String, crate::conflictlocal::SlotInfo>>>,
    /// Rest-parameter collision names visible here (own
    /// function's plus enclosing functions').
    pub(crate) rest_collided: HashSet<String>,
    /// Catch parameter names of the enclosing catch block
    /// (const redeclarations of them are illegal assignments).
    pub(crate) catch_params: std::rc::Rc<HashSet<String>>,
}

impl WalkState<'_> {
    pub(crate) fn scope(&self, suppress_values: bool) -> ExprScope<'_> {
        ExprScope {
            locals: &self.locals,
            local_types: &self.local_types,
            class: self.class,
            suppress_values,
            rest_collided: Some(&self.rest_collided),
        }
    }
}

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
    match stmt {
        Stmt::If {
            cond,
            then_branch,
            else_branch,
        } => {
            crate::lint::assign_cond_warning(surface, cond);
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
        Stmt::While { cond, body } => {
            walk_expr(src, pkg, imports, cond, &scope, surface);
            walk_stmt(src, pkg, imports, body, state, suppress_values, surface);
        }
        Stmt::DoWhile { body, cond } => {
            walk_stmt(src, pkg, imports, body, state, suppress_values, surface);
            walk_expr(src, pkg, imports, cond, &scope, surface);
        }
        Stmt::For {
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
        Stmt::ForIn {
            binding,
            target,
            body,
            ..
        } => {
            match binding {
                ForInBinding::Var(var) => {
                    walk_var(
                        src,
                        pkg,
                        imports,
                        var,
                        &scope,
                        &state.declared,
                        &state.slots,
                        &state.catch_params,
                        surface,
                    );
                }
                ForInBinding::Expr(expr) => walk_expr(src, pkg, imports, expr, &scope, surface),
            }
            walk_expr(src, pkg, imports, target, &scope, surface);
            walk_stmt(src, pkg, imports, body, state, suppress_values, surface);
        }
        Stmt::Switch { scrutinee, cases } => {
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
