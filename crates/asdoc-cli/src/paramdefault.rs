//! Parameter-default initializer diagnostics: one
//! `Parameter initializer unknown or is not a compile-
//! time constant.` per parameter at the initializer
//! node's Java position (see `news` module docs).

use asc_frontend::ast::{Expr, ExprKind, Selector, SelectorKind, XmlPart};

use crate::news::{ExprScope, PARAM_INIT_MSG, param_init_ref, walk_expr};
use crate::surface::{NewCtx, Surface, SurfaceRef};

/// Walk a parameter-default initializer (`ctx` must be
/// `NewCtx::ParamDefault`), collapsing every parameter-
/// initializer diagnostic it produces into one reference at
/// the initializer node's Java position (`ConstantEvaluator
/// .java:3230` reports once per parameter at `node.init
/// .pos()`; probed for nested operators, member/call roots,
/// and trace-rooted expressions). Conditional (unresolved-name)
/// sources keep their resolution behavior by cloning the last
/// conditional source's identity fields onto the collapsed
/// reference. Pure array/object literal roots and string-
/// literal `+` expressions also evaluate non-constant in the
/// reference (probed), reported here even though the walk
/// emits no sub-diagnostic for them.
#[allow(
    clippy::too_many_arguments,
    reason = "shared walk context (src/pkg/imports/ctx/scope) threaded explicitly"
)]
pub(crate) fn collect_param_default(
    src: &str,
    pkg: &str,
    imports: &[String],
    expr: &Expr,
    ctx: NewCtx,
    scope: &ExprScope<'_>,
    surface: &mut Surface,
) {
    let NewCtx::ParamDefault { stage, .. } = ctx else {
        walk_expr(src, pkg, imports, expr, ctx, scope, surface);
        return;
    };
    let before = surface.refs.len();
    walk_expr(src, pkg, imports, expr, ctx, scope, surface);
    let mut found = contains_bare_trace(expr)
        || has_string_concat(expr)
        || matches!(expr.kind, ExprKind::Array(_) | ExprKind::Object(_));
    let mut last_conditional: Option<SurfaceRef> = None;
    let range: Vec<SurfaceRef> = surface.refs.drain(before..).collect();
    for mut reference in range {
        let mut extracted = false;
        reference.diagnostics.retain(|(_, msg)| {
            if msg == PARAM_INIT_MSG {
                extracted = true;
                false
            } else {
                true
            }
        });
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
    if found {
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

fn is_bare_trace(callee: &Expr) -> bool {
    matches!(&callee.kind, ExprKind::Ident(name) if name == "trace")
}

/// Java `Node.pos()` derivation for an initializer expression
/// (`NodeFactory` position assignment; probed positions in
/// `docs/workflow/asdoc.md` §8): binary/conditional take the
/// left/condition position, member expressions the selector
/// position, calls the callee position, `new` the constructor
/// position, casts/assignments the value/target position,
/// unary operators the token after the operand
/// (`Parser.java:2786,2797` passes `positionOfMark()`), and a
/// bare `trace(…)` call the positionless empty statement
/// (offset 0).
fn java_pos(src: &str, expr: &Expr) -> usize {
    match &expr.kind {
        ExprKind::Call { callee, .. } if is_bare_trace(callee) => 0,
        ExprKind::Call { callee, .. } | ExprKind::New { callee, .. } => java_pos(src, callee),
        ExprKind::Member { selector, .. } => selector_pos(src, selector),
        ExprKind::Binary { left, .. } => java_pos(src, left),
        ExprKind::Conditional { cond, .. } => java_pos(src, cond),
        ExprKind::Paren(items) => items
            .first()
            .map_or(expr.span.offset, |first| java_pos(src, first)),
        ExprKind::Unary { operand, .. }
        | ExprKind::Void(operand)
        | ExprKind::Delete(operand)
        | ExprKind::Box(operand)
        | ExprKind::ToObject(operand) => next_token_offset(src, operand.span.end()),
        ExprKind::As { value, .. }
        | ExprKind::Is { value, .. }
        | ExprKind::InstanceOf { value, .. } => java_pos(src, value),
        ExprKind::Assign { target, .. } => java_pos(src, target),
        ExprKind::Coerce { expr, .. } => java_pos(src, expr),
        _ => expr.span.offset,
    }
}

/// Java position of a member selector: the selector
/// identifier (the port span starts at the `.`/`..` operator).
fn selector_pos(src: &str, selector: &Selector) -> usize {
    selector_kind_pos(src, &selector.kind, selector.span.offset)
}

fn selector_kind_pos(src: &str, kind: &SelectorKind, base: usize) -> usize {
    match kind {
        SelectorKind::Name(_) | SelectorKind::ApplyType(_) => base + 1,
        SelectorKind::Computed(inner) => java_pos(src, inner),
        SelectorKind::Qualified(_) => base,
        SelectorKind::Descendants(inner) => selector_kind_pos(src, inner, base + 2),
        SelectorKind::Filter(items) => items.first().map_or(base, |first| java_pos(src, first)),
    }
}

/// Offset of the next token at or after `from` (whitespace and
/// comments skipped), mirroring the scanner mark the parser
/// passes for unary-expression positions.
fn next_token_offset(src: &str, from: usize) -> usize {
    let bytes = src.as_bytes();
    let mut i = from.min(bytes.len());
    loop {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let rest = &src[i..];
        if let Some(stripped) = rest.strip_prefix("//") {
            match stripped.find('\n') {
                Some(nl) => i += rest.len() - stripped.len() + nl + 1,
                None => return bytes.len(),
            }
        } else if let Some(end) = rest.find("*/").filter(|_| rest.starts_with("/*")) {
            i += end + 2;
        } else {
            return i;
        }
    }
}
