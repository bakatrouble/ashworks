//! Root-identifier references in value/call position
//! (see `news` for the expression walker).

use crate::asdoc::news::{ExprScope, PARAM_INIT_MSG, param_init_ref};
use crate::asdoc::resolve::candidates_for;
use crate::asdoc::surface::{BUILTINS, NewCtx, Surface, SurfaceRef, VALUE_BUILTINS};

/// Unconditional plain undefined-method diagnostic (calling a
/// bound non-function value), paired in parameter defaults.
pub(crate) fn plain_call_ref(surface: &mut Surface, ctx: NewCtx, name: &str, offset: usize) {
    let mut diagnostics = vec![(
        offset,
        format!("Call to a possibly undefined method {name}."),
    )];
    if let NewCtx::ParamDefault { .. } = ctx {
        diagnostics.push((offset, PARAM_INIT_MSG.to_string()));
    }
    let mut reference = SurfaceRef::new(ctx.stage(), Vec::new(), diagnostics);
    reference.unconditional = true;
    reference.repeat = ctx.repeat();
    surface.refs.push(reference);
}

/// Root identifier in value or call position. Emits nothing when
/// the name is locally bound (locals, own-class members, builtins);
/// otherwise a conditional reference whose resolution `select`
/// completes against the universe (with ancestry handling).
#[expect(
    clippy::too_many_arguments,
    reason = "shared walk context (src/pkg/imports/ctx/scope) threaded explicitly"
)]
pub(crate) fn root_ref(
    name: &str,
    offset: usize,
    is_call: bool,
    src: &str,
    pkg: &str,
    imports: &[String],
    ctx: NewCtx,
    scope: &ExprScope<'_>,
    surface: &mut Surface,
) {
    let _ = src;
    if scope.suppress_values {
        return;
    }
    // Rest-collided parameters: every reference is ambiguous
    // (probed, including after a same-name local declaration).
    if scope
        .rest_collided
        .is_some_and(|collided| collided.contains(name))
    {
        crate::asdoc::conflict::ambig_ref(surface, name, offset);
        return;
    }
    if scope.locals.contains(name) {
        // Calling a non-function-typed local reports the plain
        // undefined-method error (probed for members; bare
        // locals follow the same slot-kind rule).
        if is_call
            && let Some(ty) = scope.local_types.get(name)
            && !crate::asdoc::surface::is_callable_type_token(ty)
        {
            plain_call_ref(surface, ctx, name, offset);
        } else if !is_call && let NewCtx::ParamDefault { stage, .. } = ctx {
            surface.refs.push(param_init_ref(stage, offset));
        }
        return;
    }
    if let Some(class) = scope.class
        && class.members.contains(name)
    {
        // Parameter defaults (probed): a bound call is clean
        // only for an explicitly `void`-returning method;
        // every other bound reference reports just the
        // parameter-initializer diagnostic.
        if let NewCtx::ParamDefault { stage, .. } = ctx {
            if is_call && class.noncallable.contains(name) {
                plain_call_ref(surface, ctx, name, offset);
            } else if is_call
                && class
                    .method_returns
                    .get(name)
                    .is_some_and(|ret| crate::asdoc::universe::base_of(ret) == "void")
            {
                // Clean.
            } else {
                surface.refs.push(param_init_ref(stage, offset));
            }
            return;
        }
        if is_call && class.noncallable.contains(name) {
            plain_call_ref(surface, ctx, name, offset);
        }
        return;
    }
    if BUILTINS.contains(&name) || VALUE_BUILTINS.contains(&name) {
        if let NewCtx::ParamDefault { stage, .. } = ctx {
            surface.refs.push(param_init_ref(stage, offset));
        }
        return;
    }
    let body = if is_call {
        format!("Call to a possibly undefined method {name}.")
    } else {
        format!("Access of undefined property {name}.")
    };
    let mut diagnostics = vec![(offset, body)];
    if let NewCtx::ParamDefault { .. } = ctx {
        diagnostics.push((offset, PARAM_INIT_MSG.to_string()));
    }
    let mut reference =
        SurfaceRef::new(ctx.stage(), candidates_for(pkg, imports, name), diagnostics);
    reference.ident = Some(name.to_string());
    reference.ancestry_for = scope.class.map(|class| class.owner.clone());
    reference.param_default = matches!(ctx, NewCtx::ParamDefault { .. });
    reference.is_call = is_call;
    reference.repeat = ctx.repeat();
    surface.refs.push(reference);
}
