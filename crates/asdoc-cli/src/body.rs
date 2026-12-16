//! Method-body statement walking: variable declarations, nested
//! function declarations/literals, loops, `try`/`catch`, labels
//! and `with`, collecting body-stage surface references (type
//! annotations on body declarations, catch types, break/continue
//! targets) and delegating expressions to `news`.
//!
//! Stage placement probed against the reference binary: body
//! references report after field references and are suppressed by
//! header, named-signature and literal-signature errors.

use std::collections::{HashMap, HashSet};

use asc_frontend::ast::{Expr, FunctionDef, Stmt, VarDef};

use crate::news::{ExprScope, collect_news};
use crate::precollect::WalkState;
use crate::surface::{ClassInfo, NewCtx, RefKind, RefStage, Surface, type_refs};

/// Walk one function body (method, package function, nested
/// declaration or literal) with a fresh function scope layered on
/// the outer (closure-captured) scope.
#[allow(
    clippy::too_many_arguments,
    reason = "shared walk context (src/pkg/imports/class) threaded explicitly"
)]
pub(crate) fn walk_function_body(
    src: &str,
    pkg: &str,
    imports: &[String],
    fun: &FunctionDef,
    class: Option<&ClassInfo>,
    outer_locals: &HashSet<String>,
    outer_types: &HashMap<String, String>,
    surface: &mut Surface,
) {
    let Some(body) = &fun.body else {
        return;
    };
    let mut locals = outer_locals.clone();
    let mut local_types = outer_types.clone();
    for param in &fun.sig.params {
        locals.insert(param.name.clone());
        if let Some(ty) = &param.ty {
            local_types.insert(param.name.clone(), ty.qualified());
        }
    }
    crate::precollect::precollect(body, &mut locals, &mut local_types);
    let state = WalkState {
        locals,
        local_types,
        class,
        labels: Vec::new(),
    };
    walk_stmts(src, pkg, imports, body, &state, false, surface);
}

/// Walk a class initializer block in the class scope.
pub(crate) fn walk_initializer_block(
    src: &str,
    pkg: &str,
    imports: &[String],
    stmts: &[Stmt],
    class: Option<&ClassInfo>,
    surface: &mut Surface,
) {
    let mut locals: HashSet<String> = HashSet::new();
    let mut local_types: HashMap<String, String> = HashMap::new();
    crate::precollect::precollect(stmts, &mut locals, &mut local_types);
    let state = WalkState {
        locals,
        local_types,
        class,
        labels: Vec::new(),
    };
    walk_stmts(src, pkg, imports, stmts, &state, false, surface);
}

#[allow(
    clippy::too_many_arguments,
    reason = "shared walk context (src/pkg/imports/state) threaded explicitly"
)]
pub(crate) fn walk_stmts(
    src: &str,
    pkg: &str,
    imports: &[String],
    stmts: &[Stmt],
    state: &WalkState<'_>,
    suppress_values: bool,
    surface: &mut Surface,
) {
    for stmt in stmts {
        walk_stmt(src, pkg, imports, stmt, state, suppress_values, surface);
    }
}

#[allow(
    clippy::too_many_arguments,
    reason = "shared walk context (src/pkg/imports/state) threaded explicitly"
)]
pub(crate) fn walk_stmt(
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
        Stmt::Block(inner) => walk_stmts(src, pkg, imports, inner, state, suppress_values, surface),
        Stmt::Var(var) => walk_var(src, pkg, imports, var, &scope, surface),
        Stmt::Function(fun) => {
            walk_nested_function(src, pkg, imports, fun, state, suppress_values, surface);
        }
        Stmt::Expr(expr) => collect_news(src, pkg, imports, expr, NewCtx::Body, &scope, surface),
        Stmt::If { .. }
        | Stmt::While { .. }
        | Stmt::DoWhile { .. }
        | Stmt::For { .. }
        | Stmt::ForIn { .. }
        | Stmt::Switch { .. } => {
            crate::precollect::walk_control(
                src,
                pkg,
                imports,
                stmt,
                state,
                suppress_values,
                surface,
            );
        }
        Stmt::Try { .. } => walk_try_stmt(src, pkg, imports, stmt, state, suppress_values, surface),
        Stmt::Return {
            expr: Some(expr), ..
        } => {
            walk_expr(src, pkg, imports, expr, &scope, surface);
        }
        Stmt::Throw(expr) => walk_expr(src, pkg, imports, expr, &scope, surface),
        Stmt::Break { label, span } => {
            crate::precollect::break_ref(
                src,
                "break",
                label.as_deref(),
                span.offset,
                &state.labels,
                surface,
            );
        }
        Stmt::Continue { label, span } => {
            crate::precollect::break_ref(
                src,
                "continue",
                label.as_deref(),
                span.offset,
                &state.labels,
                surface,
            );
        }
        Stmt::Labeled { label, body } => {
            let labeled = WalkState {
                locals: state.locals.clone(),
                local_types: state.local_types.clone(),
                class: state.class,
                labels: {
                    let mut labels = state.labels.clone();
                    labels.push(label.clone());
                    labels
                },
            };
            walk_stmt(src, pkg, imports, body, &labeled, suppress_values, surface);
        }
        Stmt::With { target, body } => {
            walk_expr(src, pkg, imports, target, &scope, surface);
            walk_stmt(src, pkg, imports, body, state, true, surface);
        }
        Stmt::SuperCall { args, .. } => {
            for arg in args {
                walk_expr(src, pkg, imports, arg, &scope, surface);
            }
        }
        _ => {}
    }
}

#[allow(
    clippy::too_many_arguments,
    reason = "shared walk context (src/pkg/imports/scope) threaded explicitly"
)]
pub(crate) fn walk_var(
    src: &str,
    pkg: &str,
    imports: &[String],
    var: &VarDef,
    scope: &ExprScope<'_>,
    surface: &mut Surface,
) {
    for binding in &var.bindings {
        crate::lint::var_warning(surface, binding);
        if let Some(ty) = &binding.ty {
            type_refs(
                src,
                pkg,
                imports,
                ty,
                RefStage::Body,
                RefKind::Type,
                surface,
            );
        }
        if let Some(init) = &binding.init {
            collect_news(src, pkg, imports, init, NewCtx::Body, scope, surface);
        }
    }
}

#[allow(
    clippy::too_many_arguments,
    reason = "shared walk context (src/pkg/imports/scope) threaded explicitly"
)]
pub(crate) fn walk_expr(
    src: &str,
    pkg: &str,
    imports: &[String],
    expr: &Expr,
    scope: &ExprScope<'_>,
    surface: &mut Surface,
) {
    collect_news(src, pkg, imports, expr, NewCtx::Body, scope, surface);
}

#[allow(
    clippy::too_many_arguments,
    reason = "shared walk context (src/pkg/imports/state) threaded explicitly"
)]
fn walk_nested_function(
    src: &str,
    pkg: &str,
    imports: &[String],
    fun: &FunctionDef,
    state: &WalkState<'_>,
    suppress_values: bool,
    surface: &mut Surface,
) {
    crate::surface::literal_sig_refs_fun(src, pkg, imports, fun, surface);
    for param in &fun.sig.params {
        if let Some(default) = &param.default {
            let mut locals = state.locals.clone();
            locals.insert(param.name.clone());
            let inner = ExprScope {
                locals: &locals,
                local_types: &state.local_types,
                class: state.class,
                suppress_values,
            };
            collect_news(
                src,
                pkg,
                imports,
                default,
                NewCtx::ParamDefault {
                    start: default.span.offset,
                    stage: RefStage::Body,
                },
                &inner,
                surface,
            );
        }
    }
    walk_function_body(
        src,
        pkg,
        imports,
        fun,
        state.class,
        &state.locals,
        &state.local_types,
        surface,
    );
}

#[allow(
    clippy::too_many_arguments,
    reason = "shared walk context (src/pkg/imports/state) threaded explicitly"
)]
fn walk_try_stmt(
    src: &str,
    pkg: &str,
    imports: &[String],
    stmt: &Stmt,
    state: &WalkState<'_>,
    suppress_values: bool,
    surface: &mut Surface,
) {
    let Stmt::Try {
        body,
        catches,
        finally,
        ..
    } = stmt
    else {
        return;
    };
    walk_stmt(src, pkg, imports, body, state, suppress_values, surface);
    for catch in catches {
        crate::lint::param_warning(surface, &catch.param);
        if let Some(ty) = &catch.param.ty {
            type_refs(
                src,
                pkg,
                imports,
                ty,
                RefStage::Body,
                RefKind::Type,
                surface,
            );
        }
        let mut catch_state = WalkState {
            locals: state.locals.clone(),
            local_types: state.local_types.clone(),
            class: state.class,
            labels: state.labels.clone(),
        };
        catch_state.locals.insert(catch.param.name.clone());
        if let Some(ty) = &catch.param.ty {
            catch_state
                .local_types
                .insert(catch.param.name.clone(), ty.qualified());
        }
        walk_stmt(
            src,
            pkg,
            imports,
            &catch.body,
            &catch_state,
            suppress_values,
            surface,
        );
    }
    if let Some(fin) = finally {
        walk_stmt(src, pkg, imports, fin, state, suppress_values, surface);
    }
}

#[allow(
    clippy::too_many_arguments,
    reason = "shared walk context (src/pkg/imports/ctx/scope) threaded explicitly"
)]
pub(crate) fn walk_literal(
    src: &str,
    pkg: &str,
    imports: &[String],
    fun: &asc_frontend::ast::FunctionDef,
    ctx: NewCtx,
    scope: &ExprScope<'_>,
    surface: &mut Surface,
) {
    crate::surface::literal_sig_refs_fun(src, pkg, imports, fun, surface);
    let mut locals = scope.locals.clone();
    let mut local_types = scope.local_types.clone();
    for param in &fun.sig.params {
        locals.insert(param.name.clone());
        if let Some(ty) = &param.ty {
            local_types.insert(param.name.clone(), ty.qualified());
        }
    }
    let inner = ExprScope {
        locals: &locals,
        local_types: &local_types,
        class: scope.class,
        suppress_values: scope.suppress_values,
    };
    for param in &fun.sig.params {
        if let Some(default) = &param.default {
            crate::news::walk_expr(
                src,
                pkg,
                imports,
                default,
                NewCtx::ParamDefault {
                    start: default.span.offset,
                    stage: ctx.stage(),
                },
                &inner,
                surface,
            );
        }
    }
    crate::body::walk_function_body(
        src,
        pkg,
        imports,
        fun,
        scope.class,
        scope.locals,
        scope.local_types,
        surface,
    );
}
