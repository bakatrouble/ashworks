//! Expression-position surface references: `new` initializers,
//! casts, `Vector.<T>` in expression position, root identifier
//! value references, member-access checks and function literals,
//! in field-initializer, parameter-default and body contexts.
//! Messages and stage placement probed against the reference
//! binary (see `docs/workflow/asdoc.md` §7).
//!
//! - Field initializers report each failure twice; bodies once.
//! - Parameter defaults additionally report
//!   `Parameter initializer unknown or is not a compile-time
//!   constant.` once per parameter (even when it resolves —
//!   probed), except calls to known user functions. The
//!   reference reports it at the initializer node's position
//!   (`ConstantEvaluator.java:3230`, `node.init.pos()`), where
//!   ASC node positions derive from the left operand (binary,
//!   conditional), the selector (member), the callee (call/new)
//!   or the token after the operand (unary); a bare `trace()`
//!   call parses to a positionless empty statement under the
//!   default `omitTrace` (`NodeFactory.java:274-283`,
//!   `SymbolTable.java:230`), so trace-rooted initializers
//!   report at file offset 0 (`(1): col: 1`). See
//!   `collect_param_default`.
//! - Casts (`as`/`is`/`instanceof`) report
//!   `Access of undefined property …`, not type-not-found.

use std::collections::{HashMap, HashSet};

use asc_frontend::ast::{Expr, ExprKind, SelectorKind};

use crate::asdoc::news_walk::NewsWalker;
use crate::asdoc::resolve::candidates_for;
use crate::asdoc::surface::{
    BUILTINS, ClassInfo, NewCtx, RefStage, Surface, SurfaceRef, VALUE_BUILTINS, leaf_of,
};

pub(crate) const PARAM_INIT_MSG: &str =
    "Parameter initializer unknown or is not a compile-time constant.";

/// Lexical scope facts for expression walking.
pub(crate) struct ExprScope<'a> {
    pub locals: &'a HashSet<String>,
    pub local_types: &'a HashMap<String, String>,
    pub class: Option<&'a ClassInfo>,
    /// Inside `with`: bare value references are suppressed
    /// (probed); type references are not.
    pub suppress_values: bool,
    /// Rest-parameter collision names of enclosing functions
    /// (references to them are ambiguous; see `conflict`).
    pub rest_collided: Option<&'a HashSet<String>>,
}

/// Walk one surface expression collecting references.
pub(crate) fn collect_news(
    src: &str,
    pkg: &str,
    imports: &[String],
    expr: &Expr,
    ctx: NewCtx,
    scope: &ExprScope<'_>,
    surface: &mut Surface,
) {
    walk_expr(src, pkg, imports, expr, ctx, scope, surface);
}

pub(crate) fn walk_expr(
    src: &str,
    pkg: &str,
    imports: &[String],
    expr: &Expr,
    ctx: NewCtx,
    scope: &ExprScope<'_>,
    surface: &mut Surface,
) {
    let mut walker = NewsWalker {
        src,
        pkg,
        imports,
        ctx,
        scope,
        surface,
    };
    asc_frontend::visit::Visit::visit_expr(&mut walker, expr);
}

pub(crate) fn param_init_ref(stage: RefStage, offset: usize) -> SurfaceRef {
    let mut reference = SurfaceRef::new(
        stage,
        Vec::new(),
        vec![(offset, PARAM_INIT_MSG.to_string())],
    );
    reference.unconditional = true;
    reference
}

pub(crate) fn classify_new_callee(
    src: &str,
    pkg: &str,
    imports: &[String],
    callee: &Expr,
    ctx: NewCtx,
    scope: &ExprScope<'_>,
    surface: &mut Surface,
) {
    // `new Vector.<T>(…)` — callee is a templatized member.
    if let ExprKind::Member { base, selector } = &callee.kind
        && let SelectorKind::ApplyType(args) = &selector.kind
    {
        let base_text = src
            .get(base.span.offset..base.span.end())
            .unwrap_or_default()
            .trim();
        let anchor = base.span.offset + leaf_of(base_text).1;
        for arg in args {
            crate::asdoc::member::vector_arg_refs_at(
                src, pkg, imports, arg, ctx, anchor, false, surface,
            );
        }
        if let NewCtx::ParamDefault { stage, .. } = ctx {
            surface.refs.push(param_init_ref(stage, anchor));
        }
        return;
    }
    let text = src
        .get(callee.span.offset..callee.span.end())
        .unwrap_or_default()
        .trim();
    let start = callee.span.offset;
    if is_ident(text) {
        let bound = scope.locals.contains(text)
            || scope
                .class
                .is_some_and(|class| class.members.contains(text));
        if bound || BUILTINS.contains(&text) || VALUE_BUILTINS.contains(&text) {
            if let NewCtx::ParamDefault { stage, .. } = ctx {
                surface.refs.push(param_init_ref(stage, start));
            }
            return;
        }
        let mut reference = SurfaceRef::new(
            ctx.stage(),
            candidates_for(pkg, imports, text),
            vec![(
                start,
                format!("Call to a possibly undefined method {text}."),
            )],
        );
        reference.repeat = ctx.repeat();
        surface.refs.push(reference);
        if let NewCtx::ParamDefault { stage, .. } = ctx {
            surface.refs.push(param_init_ref(stage, start));
        }
        return;
    }
    // Dotted callee (`other.Thing`): resolved only when the full
    // dotted name is a loaded type, or the first segment is a
    // bound type name (probed); otherwise Access at the first
    // segment. Dotted expression references never pull units.
    if text.contains("::") {
        return;
    }
    let segments: Vec<&str> = text.split('.').map(str::trim).collect();
    if segments.len() < 2 || !segments.iter().all(|s| is_ident(s)) {
        return;
    }
    let first = segments[0];
    if BUILTINS.contains(&first) {
        return;
    }
    let leaf_off = text.rfind('.').map_or(0, |pos| pos + 1);
    let mut candidates = vec![segments.join(".")];
    for candidate in candidates_for(pkg, imports, first) {
        if !candidates.contains(&candidate) {
            candidates.push(candidate);
        }
    }
    let mut reference = SurfaceRef::new(
        ctx.stage(),
        candidates,
        vec![(start, format!("Access of undefined property {first}."))],
    );
    reference.allow_file = false;
    reference.repeat = ctx.repeat();
    surface.refs.push(reference);
    if let NewCtx::ParamDefault { stage, .. } = ctx {
        surface.refs.push(param_init_ref(stage, start + leaf_off));
    }
}

/// `kWarning_BadArrayCast` / `kWarning_BadDateCast`: a non-`new`
/// call whose resolved callee leaf is `Array` or `Date`
/// (`LintEvaluator.java:317-326`). The reference keys on
/// `node.ref.name` only — shadowing locals, parameters, fields
/// and members all warn (probed); the warning position is the
/// call node position, i.e. the callee leaf. Parenthesized or
/// computed callees do not warn (their ref does not resolve to
/// the builtin name; probed). Other call warnings (`XML`,
/// `Boolean()`, `Number("")`) are default-disabled in the
/// reference config (`CompilerConfiguration.java:2344,2575,
/// 2595,2995,3079`), so only these two are emitted.
pub(crate) fn cast_call_warning(src: &str, callee: &Expr, surface: &mut Surface) {
    let (name, offset) = match &callee.kind {
        ExprKind::Ident(name) => (name.as_str(), callee.span.offset),
        ExprKind::Member { selector, .. } => match &selector.kind {
            SelectorKind::Name(name) => (
                name.as_str(),
                crate::asdoc::chain::name_offset(src, selector, name),
            ),
            _ => return,
        },
        _ => return,
    };
    let msg = match name {
        "Array" => crate::asdoc::lint::BAD_ARRAY_CAST_MSG,
        "Date" => crate::asdoc::lint::BAD_DATE_CAST_MSG,
        _ => return,
    };
    surface.warnings.push((offset, msg.to_string()));
}

fn is_ident(text: &str) -> bool {
    !text.is_empty()
        && text
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || matches!(c, '_' | '$'))
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '$'))
}
