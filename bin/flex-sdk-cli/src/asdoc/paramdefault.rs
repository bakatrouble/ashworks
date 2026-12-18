//! Parameter-default initializer diagnostics: one
//! `Parameter initializer unknown or is not a compile-
//! time constant.` per parameter at the initializer
//! node's Java position (see `news` module docs).

use asc_frontend::ast::{Expr, ExprKind, Selector, SelectorKind, TypeExpression, XmlPart};

use crate::asdoc::constdefault::{
    has_unknown_const_binary, has_unknown_const_unary, incompatible_message,
};
use crate::asdoc::javapos::{is_bare_trace, java_pos};
use crate::asdoc::news::{ExprScope, PARAM_INIT_MSG, param_init_ref, walk_expr};
use crate::asdoc::surface::{NewCtx, Surface, SurfaceRef};

/// Walk a parameter-default initializer (`ctx` must be
/// `NewCtx::ParamDefault`), collapsing every parameter-
/// initializer diagnostic it produces into one reference at
/// the initializer node's Java position (`ConstantEvaluator
/// .java:3230` reports once per parameter at `node.init
/// .pos()`; probed for nested operators, member/call roots,
/// and trace-rooted expressions). Conditional (unresolved-name)
/// sources keep their resolution behavior by cloning the last
/// conditional source's identity fields onto the collapsed
/// reference. Pure array/object literal roots, string-literal
/// `+` expressions, and function-literal roots also evaluate
/// non-constant in the reference (probed), reported here even
/// though the walk emits no sub-diagnostic for them.
/// Constant literal roots instead go through the reference's
/// default-value type check (`checkDefaultValue`,
/// `ConstantEvaluator.java:3041`): an incompatible constant
/// type reports `Incompatible default value of type … where
/// … is expected.` at the same position.
#[allow(
    clippy::too_many_arguments,
    reason = "shared walk context (src/pkg/imports/ctx/scope/param_ty) threaded explicitly"
)]
pub(crate) fn collect_param_default(
    src: &str,
    pkg: &str,
    imports: &[String],
    expr: &Expr,
    ctx: NewCtx,
    scope: &ExprScope<'_>,
    surface: &mut Surface,
    param_ty: Option<&TypeExpression>,
) {
    let NewCtx::ParamDefault { stage, .. } = ctx else {
        walk_expr(src, pkg, imports, expr, ctx, scope, surface);
        return;
    };
    let before = surface.refs.len();
    walk_expr(src, pkg, imports, expr, ctx, scope, surface);
    let members = scope.class.map(|class| &class.member_types);
    let mut found = contains_bare_trace(expr)
        || has_string_concat(expr)
        || has_unknown_const_binary(expr, scope.local_types, members)
        || has_unknown_const_unary(expr, scope.local_types, members)
        || matches!(
            expr.kind,
            ExprKind::Array(_) | ExprKind::Object(_) | ExprKind::Function(_)
        );
    let mut fn_spans: Vec<(usize, usize)> = Vec::new();
    collect_fn_spans(expr, &mut fn_spans);
    let mut last_conditional: Option<SurfaceRef> = None;
    let range: Vec<SurfaceRef> = surface.refs.drain(before..).collect();
    for mut reference in range {
        let mut extracted = false;
        // Diagnostics inside nested function literals belong
        // to those literals' own parameters (probed: inner
        // defaults report separately) and stay untouched.
        let mut kept: Vec<(usize, String)> = Vec::new();
        for (offset, msg) in reference.diagnostics.drain(..) {
            let in_fn = fn_spans
                .iter()
                .any(|&(start, end)| offset >= start && offset < end);
            if msg == PARAM_INIT_MSG && !in_fn {
                extracted = true;
            } else {
                kept.push((offset, msg));
            }
        }
        reference.diagnostics = kept;
        if extracted {
            found = true;
            if reference.param_default && !reference.unconditional {
                last_conditional = Some(reference.clone());
                // The collapsed reference (cloned above) now
                // carries the initializer diagnostic alone;
                // the trimmed source must resolve as a plain
                // reference so resolution cannot synthesize a
                // second initializer diagnostic for it.
                reference.param_default = false;
            }
        }
        // Keep references whose diagnostics are only produced
        // at resolution (member checks); drop pure
        // parameter-initializer references emptied above.
        if !reference.diagnostics.is_empty()
            || reference.member_check.is_some()
            || reference.ident.is_some()
        {
            surface.refs.push(reference);
        }
    }
    // Operand coercions from evaluating the initializer
    // (`ConstantEvaluator` binary/unary evaluation) report
    // after the walk's own diagnostics and before the
    // collapsed initializer diagnostic (probed order).
    for (offset, message) in crate::asdoc::coercion::operand_coercions(
        expr,
        src,
        scope.local_types,
        scope.class.map(|class| &class.member_types),
    ) {
        let mut reference = SurfaceRef::new(stage, Vec::new(), vec![(offset, message)]);
        reference.unconditional = true;
        surface.refs.push(reference);
    }
    if let Some(message) = incompatible_message(param_ty, expr) {
        let mut reference =
            SurfaceRef::new(stage, Vec::new(), vec![(java_pos(src, expr), message)]);
        reference.unconditional = true;
        surface.refs.push(reference);
    } else if found {
        let pos = java_pos(src, expr);
        let mut collapsed = param_init_ref(stage, pos);
        if let Some(source) = last_conditional {
            collapsed.unconditional = false;
            collapsed.param_default = true;
            collapsed.ident = source.ident;
            collapsed.ancestry_for = source.ancestry_for;
            collapsed.candidates = source.candidates;
            collapsed.is_call = source.is_call;
        }
        surface.refs.push(collapsed);
    }
}

/// Spans of function literals in the expression (not descended
/// into): their own parameters' diagnostics report separately.
fn collect_fn_spans(expr: &Expr, out: &mut Vec<(usize, usize)>) {
    match &expr.kind {
        ExprKind::Function(_) => out.push((expr.span.offset, expr.span.end())),
        ExprKind::Call { callee, args } | ExprKind::New { callee, args } => {
            collect_fn_spans(callee, out);
            for arg in args {
                collect_fn_spans(arg, out);
            }
        }
        ExprKind::Member { base, selector } => {
            collect_fn_spans(base, out);
            collect_selector_fn_spans(&selector.kind, out);
        }
        ExprKind::Binary { left, right, .. } => {
            collect_fn_spans(left, out);
            collect_fn_spans(right, out);
        }
        ExprKind::Conditional {
            cond,
            then_branch,
            else_branch,
        } => {
            collect_fn_spans(cond, out);
            collect_fn_spans(then_branch, out);
            collect_fn_spans(else_branch, out);
        }
        ExprKind::Unary { operand, .. }
        | ExprKind::Void(operand)
        | ExprKind::Delete(operand)
        | ExprKind::Box(operand)
        | ExprKind::ToObject(operand) => collect_fn_spans(operand, out),
        ExprKind::Paren(items) | ExprKind::Array(items) | ExprKind::Vector { items, .. } => {
            for item in items {
                collect_fn_spans(item, out);
            }
        }
        ExprKind::Object(pairs) => {
            for (_, value) in pairs {
                collect_fn_spans(value, out);
            }
        }
        ExprKind::As { value, .. }
        | ExprKind::Is { value, .. }
        | ExprKind::InstanceOf { value, .. } => collect_fn_spans(value, out),
        ExprKind::Assign { target, value, .. } => {
            collect_fn_spans(target, out);
            collect_fn_spans(value, out);
        }
        ExprKind::Coerce { expr, .. } => collect_fn_spans(expr, out),
        ExprKind::Xml { parts, .. } => {
            for part in parts {
                if let XmlPart::Expr(inner) = part {
                    collect_fn_spans(inner, out);
                }
            }
        }
        ExprKind::Qualified(q) => {
            if let Some(inner) = &q.computed {
                collect_fn_spans(inner, out);
            }
        }
        _ => {}
    }
}

fn collect_selector_fn_spans(kind: &SelectorKind, out: &mut Vec<(usize, usize)>) {
    match kind {
        SelectorKind::Computed(inner) => collect_fn_spans(inner, out),
        SelectorKind::Qualified(q) => {
            if let Some(inner) = &q.computed {
                collect_fn_spans(inner, out);
            }
        }
        SelectorKind::Descendants(inner) => collect_selector_fn_spans(inner, out),
        SelectorKind::Filter(items) => {
            for item in items {
                collect_fn_spans(item, out);
            }
        }
        SelectorKind::Name(_) | SelectorKind::ApplyType(_) => {}
    }
}

/// Whether an expression contains a bare `trace(…)` call (no
/// receiver). Under the default `omitTrace` the reference
/// parser replaces exactly these calls with a positionless
/// empty statement (`NodeFactory.java:274-283`), making any
/// enclosing initializer non-constant; function-literal
/// bodies are not descended into.
fn contains_bare_trace(expr: &Expr) -> bool {
    match &expr.kind {
        ExprKind::Call { callee, args } => {
            is_bare_trace(callee)
                || contains_bare_trace(callee)
                || args.iter().any(contains_bare_trace)
        }
        ExprKind::New { callee, args } => {
            contains_bare_trace(callee) || args.iter().any(contains_bare_trace)
        }
        ExprKind::Member { base, selector } => {
            contains_bare_trace(base) || selector_contains_bare_trace(selector)
        }
        ExprKind::Binary { left, right, .. } => {
            contains_bare_trace(left) || contains_bare_trace(right)
        }
        ExprKind::Conditional {
            cond,
            then_branch,
            else_branch,
        } => {
            contains_bare_trace(cond)
                || contains_bare_trace(then_branch)
                || contains_bare_trace(else_branch)
        }
        ExprKind::Unary { operand, .. }
        | ExprKind::Void(operand)
        | ExprKind::Delete(operand)
        | ExprKind::Box(operand)
        | ExprKind::ToObject(operand) => contains_bare_trace(operand),
        ExprKind::Paren(items) | ExprKind::Array(items) | ExprKind::Vector { items, .. } => {
            items.iter().any(contains_bare_trace)
        }
        ExprKind::Object(pairs) => pairs.iter().any(|(_, value)| contains_bare_trace(value)),
        ExprKind::As { value, .. }
        | ExprKind::Is { value, .. }
        | ExprKind::InstanceOf { value, .. } => contains_bare_trace(value),
        ExprKind::Assign { target, value, .. } => {
            contains_bare_trace(target) || contains_bare_trace(value)
        }
        ExprKind::Coerce { expr, .. } => contains_bare_trace(expr),
        ExprKind::Xml { parts, .. } => parts
            .iter()
            .any(|part| matches!(part, XmlPart::Expr(inner) if contains_bare_trace(inner))),
        ExprKind::Qualified(q) => q
            .computed
            .as_ref()
            .is_some_and(|inner| contains_bare_trace(inner)),
        _ => false,
    }
}

fn selector_contains_bare_trace(selector: &Selector) -> bool {
    selector_kind_contains(&selector.kind)
}

fn selector_kind_contains(kind: &SelectorKind) -> bool {
    match kind {
        SelectorKind::Computed(inner) => contains_bare_trace(inner),
        SelectorKind::Qualified(q) => q
            .computed
            .as_ref()
            .is_some_and(|inner| contains_bare_trace(inner)),
        SelectorKind::Descendants(inner) => selector_kind_contains(inner),
        SelectorKind::Filter(items) => items.iter().any(contains_bare_trace),
        SelectorKind::Name(_) | SelectorKind::ApplyType(_) => false,
    }
}

/// Whether the expression contains a `+` whose operand is a
/// string literal (through parentheses): the reference's
/// constant evaluator does not fold string concatenation, so
/// such an initializer is non-constant even when both sides
/// are literals (probed).
fn has_string_concat(expr: &Expr) -> bool {
    match &expr.kind {
        ExprKind::Binary { op, left, right } => {
            (*op == asc_frontend::ast::BinOp::Add
                && (is_string_literal(left) || is_string_literal(right)))
                || has_string_concat(left)
                || has_string_concat(right)
        }
        ExprKind::Paren(items) => items.iter().any(has_string_concat),
        _ => false,
    }
}

fn is_string_literal(expr: &Expr) -> bool {
    match &expr.kind {
        ExprKind::Str(_) => true,
        ExprKind::Paren(items) => items.first().is_some_and(is_string_literal),
        _ => false,
    }
}
