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

use crate::asdoc::news::{ExprScope, collect_news};
use crate::asdoc::precollect::WalkState;
use crate::asdoc::surface::{ClassInfo, NewCtx, RefKind, RefStage, Surface, type_refs};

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
    outer_collided: &HashSet<String>,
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
    crate::asdoc::precollect::precollect(body, &mut locals, &mut local_types);
    let mut slot_map: HashMap<String, crate::asdoc::conflictlocal::SlotInfo> = HashMap::new();
    crate::asdoc::conflictlocal::seed_param_slots(&fun.sig.params, &mut slot_map);
    let own_collisions = crate::asdoc::conflict::rest_collisions(&fun.sig.params);
    let mut rest_collided = outer_collided.clone();
    for (name, _, _) in &own_collisions {
        rest_collided.insert(name.clone());
    }
    let uses_before: Vec<(String, usize)> = own_collisions
        .iter()
        .map(|(name, _, _)| {
            (
                name.clone(),
                surface.rest_uses.get(name).copied().unwrap_or(0),
            )
        })
        .collect();
    let state = WalkState {
        locals,
        local_types,
        class,
        labels: Vec::new(),
        declared: crate::asdoc::lint::new_declared_map(),
        return_ty: fun
            .sig
            .return_type
            .as_ref()
            .map(asc_frontend::ast::TypeExpression::qualified),
        slots: std::rc::Rc::new(std::cell::RefCell::new(slot_map)),
        rest_collided,
        catch_params: std::rc::Rc::new(HashSet::new()),
    };
    walk_stmts(src, pkg, imports, body, &state, false, surface);
    // A rest-collided name with no recorded use in this body
    // (nested closures included) reports at both parameters
    // (probed); recorded uses already reported at their sites.
    for (name, named_span, rest_span) in &own_collisions {
        let before = uses_before
            .iter()
            .find(|(n, _)| n == name)
            .map_or(0, |(_, count)| *count);
        if surface.rest_uses.get(name).copied().unwrap_or(0) == before {
            crate::asdoc::conflict::ambig_ref(surface, name, named_span.offset);
            crate::asdoc::conflict::ambig_ref(surface, name, rest_span.offset);
        }
    }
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
    crate::asdoc::precollect::precollect(stmts, &mut locals, &mut local_types);
    let state = WalkState {
        locals,
        local_types,
        class,
        labels: Vec::new(),
        declared: crate::asdoc::lint::new_declared_map(),
        return_ty: None,
        slots: std::rc::Rc::new(std::cell::RefCell::new(HashMap::new())),
        rest_collided: HashSet::new(),
        catch_params: std::rc::Rc::new(HashSet::new()),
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
        Stmt::Var(var) => {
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
        Stmt::Function(fun) => {
            crate::asdoc::nested::walk_nested_function(
                src,
                pkg,
                imports,
                fun,
                state,
                suppress_values,
                surface,
            );
        }
        Stmt::Expr(expr) => collect_news(src, pkg, imports, expr, NewCtx::Body, &scope, surface),
        Stmt::If { .. }
        | Stmt::While { .. }
        | Stmt::DoWhile { .. }
        | Stmt::For { .. }
        | Stmt::ForIn { .. }
        | Stmt::Switch { .. } => {
            crate::asdoc::controlwalk::walk_control(
                src,
                pkg,
                imports,
                stmt,
                state,
                suppress_values,
                surface,
            );
        }
        Stmt::Try { .. } => {
            crate::asdoc::nested::walk_try_stmt(src, pkg, imports, stmt, state, suppress_values, surface);
        }
        Stmt::Return {
            expr: Some(expr), ..
        } => {
            crate::asdoc::lint::return_neg_uint_warning(surface, expr, state.return_ty.as_deref());
            walk_expr(src, pkg, imports, expr, &scope, surface);
        }
        Stmt::Throw(expr) => walk_expr(src, pkg, imports, expr, &scope, surface),
        Stmt::Break { label, span } => {
            crate::asdoc::precollect::break_ref(
                src,
                "break",
                label.as_deref(),
                span.offset,
                &state.labels,
                surface,
            );
        }
        Stmt::Continue { label, span } => {
            crate::asdoc::precollect::break_ref(
                src,
                "continue",
                label.as_deref(),
                span.offset,
                &state.labels,
                surface,
            );
        }
        Stmt::Labeled { label, body } => {
            walk_labeled(
                src,
                pkg,
                imports,
                label,
                body,
                state,
                suppress_values,
                surface,
            );
        }
        Stmt::With { target, body } => {
            walk_expr(src, pkg, imports, target, &scope, surface);
            walk_stmt(src, pkg, imports, body, state, true, surface);
        }
        Stmt::SuperCall { args, .. } => {
            walk_super_call(src, pkg, imports, args, state, &scope, surface);
        }
        _ => {}
    }
}

#[allow(
    clippy::too_many_arguments,
    reason = "shared walk context (src/pkg/imports/state) threaded explicitly"
)]
fn walk_labeled(
    src: &str,
    pkg: &str,
    imports: &[String],
    label: &str,
    body: &Stmt,
    state: &WalkState<'_>,
    suppress_values: bool,
    surface: &mut Surface,
) {
    let labeled = WalkState {
        locals: state.locals.clone(),
        local_types: state.local_types.clone(),
        class: state.class,
        declared: state.declared.clone(),
        return_ty: state.return_ty.clone(),
        slots: state.slots.clone(),
        rest_collided: state.rest_collided.clone(),
        catch_params: state.catch_params.clone(),
        labels: {
            let mut labels = state.labels.clone();
            labels.push(label.to_string());
            labels
        },
    };
    walk_stmt(src, pkg, imports, body, &labeled, suppress_values, surface);
}

#[allow(
    clippy::too_many_arguments,
    reason = "shared walk context (src/pkg/imports/state/scope) threaded explicitly"
)]
fn walk_super_call(
    src: &str,
    pkg: &str,
    imports: &[String],
    args: &[Expr],
    state: &WalkState<'_>,
    scope: &ExprScope<'_>,
    surface: &mut Surface,
) {
    for (index, arg) in args.iter().enumerate() {
        if let Some(offset) = crate::asdoc::lint::negative_literal(arg)
            && let Some(class) = state.class
        {
            surface.neg_uint.push(crate::asdoc::surface::NegUintCandidate {
                offset,
                kind: crate::asdoc::surface::NegUintKind::Arg(
                    crate::asdoc::surface::NegUintCallee::Super(class.owner.clone()),
                    index,
                ),
            });
        }
        walk_expr(src, pkg, imports, arg, scope, surface);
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
    declared: &crate::asdoc::lint::DeclaredMap,
    slots: &std::rc::Rc<std::cell::RefCell<HashMap<String, crate::asdoc::conflictlocal::SlotInfo>>>,
    catch_params: &HashSet<String>,
    surface: &mut Surface,
) {
    for binding in &var.bindings {
        // Const redeclaration of the enclosing catch parameter:
        // its initializer illegally assigns the const slot
        // (probed); without an initializer it stays silent.
        let catch_reuse = var.is_const && catch_params.contains(&binding.name);
        crate::asdoc::lint::binding_warnings(surface, var.is_const, binding, catch_reuse);
        if catch_reuse && binding.init.is_some() {
            crate::asdoc::conflict::body_ref(
                surface,
                binding.span.offset,
                "Illegal assignment to a variable specified as constant.".to_string(),
            );
        }
        crate::asdoc::lint::dup_var_warning(surface, var.is_const, binding, declared);
        crate::asdoc::conflictlocal::local_conflict_check(surface, var.is_const, binding, slots);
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
