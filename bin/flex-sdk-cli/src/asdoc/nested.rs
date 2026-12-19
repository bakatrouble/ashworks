//! Nested function declarations and function literals:
//! literal-signature references, parameter defaults in the
//! enclosing scope, and bodies walked with a fresh function
//! scope layered on the captured outer scope.

use std::collections::HashSet;

use asc_frontend::ast::{FunctionDef, Stmt, StmtKind};

use crate::asdoc::body::{walk_function_body, walk_stmt};
use crate::asdoc::news::ExprScope;
use crate::asdoc::paramdefault::collect_param_default;
use crate::asdoc::precollect::WalkState;
use crate::asdoc::surface::{NewCtx, RefKind, RefStage, Surface, type_refs};

#[allow(
    clippy::too_many_arguments,
    reason = "shared walk context (src/pkg/imports/state) threaded explicitly"
)]
pub(crate) fn walk_nested_function(
    src: &str,
    pkg: &str,
    imports: &[String],
    fun: &FunctionDef,
    state: &WalkState<'_>,
    suppress_values: bool,
    surface: &mut Surface,
) {
    crate::asdoc::surface::literal_sig_refs_fun(src, pkg, imports, fun, surface);
    for param in &fun.sig.params {
        if let Some(default) = &param.default {
            let mut locals = state.locals.clone();
            locals.insert(param.name.to_string());
            let inner = ExprScope {
                locals: &locals,
                local_types: &state.local_types,
                class: state.class,
                suppress_values,
                rest_collided: Some(&state.rest_collided),
            };
            collect_param_default(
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
                param.ty.as_ref(),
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
        &state.rest_collided,
        surface,
    );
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
    crate::asdoc::surface::literal_sig_refs_fun(src, pkg, imports, fun, surface);
    let mut locals = scope.locals.clone();
    let mut local_types = scope.local_types.clone();
    for param in &fun.sig.params {
        locals.insert(param.name.to_string());
        if let Some(ty) = &param.ty {
            local_types.insert(param.name.to_string(), ty.qualified());
        }
    }
    let inner = ExprScope {
        locals: &locals,
        local_types: &local_types,
        class: scope.class,
        suppress_values: scope.suppress_values,
        rest_collided: scope.rest_collided,
    };
    for param in &fun.sig.params {
        if let Some(default) = &param.default {
            crate::asdoc::paramdefault::collect_param_default(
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
                param.ty.as_ref(),
            );
        }
    }
    let empty_collided: HashSet<String> = HashSet::new();
    crate::asdoc::body::walk_function_body(
        src,
        pkg,
        imports,
        fun,
        scope.class,
        scope.locals,
        scope.local_types,
        scope.rest_collided.unwrap_or(&empty_collided),
        surface,
    );
}

#[allow(
    clippy::too_many_arguments,
    reason = "shared walk context (src/pkg/imports/state) threaded explicitly"
)]
pub(crate) fn walk_try_stmt(
    src: &str,
    pkg: &str,
    imports: &[String],
    stmt: &Stmt,
    state: &WalkState<'_>,
    suppress_values: bool,
    surface: &mut Surface,
) {
    let StmtKind::Try {
        body,
        catches,
        finally,
        ..
    } = &stmt.kind
    else {
        return;
    };
    walk_stmt(src, pkg, imports, body, state, suppress_values, surface);
    for catch in catches {
        crate::asdoc::lint::param_warning(surface, &catch.param);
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
            declared: state.declared.clone(),
            return_ty: state.return_ty.clone(),
            slots: state.slots.clone(),
            rest_collided: state.rest_collided.clone(),
            catch_params: std::rc::Rc::new([catch.param.name.to_string()].into_iter().collect()),
        };
        catch_state.locals.insert(catch.param.name.to_string());
        if let Some(ty) = &catch.param.ty {
            catch_state
                .local_types
                .insert(catch.param.name.to_string(), ty.qualified());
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
