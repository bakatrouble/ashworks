//! Validate: literal-argument coercion errors beside arity
//! errors (`Context.coerce`, `Context.java:778,788`;
//! `ConstantEvaluator.java:2182-2197`).

use super::tables::MethodSig;
use ash_asc_parser::ast::{Expr, ExprKind};

fn is_numeric_ty(ty: &str) -> bool {
    matches!(ty, "int" | "uint" | "Number" | "double" | "decimal")
}

/// Printed expected type for coercion messages (dotted package
/// forms print in colon form, mirroring the Resolver's
/// `printed_type`).
fn printed_expected(ty: &str) -> String {
    let parsed =
        ash_asc_parser::ast::TypeRef::from_printed(ty, ash_asc_parser::lexer::Span::default());
    if ty.contains(':') || parsed.is_apply() {
        return ty.to_string();
    }
    match ty.rsplit_once('.') {
        Some((pkg, simple)) if !pkg.is_empty() => format!("{pkg}:{simple}"),
        _ => ty.to_string(),
    }
}

/// Static type of a literal argument (mirrors the Resolver's
/// `infer_type` literal shapes: string/number/boolean/null/object
/// literals, parenthesized forms, unary-minus numbers).
fn literal_arg_type(expr: &Expr) -> Option<&'static str> {
    match &expr.kind {
        ExprKind::Paren(items) if items.len() == 1 => literal_arg_type(&items[0]),
        ExprKind::Box(inner) | ExprKind::ToObject(inner) => literal_arg_type(inner),
        ExprKind::Str(_) => Some("String"),
        ExprKind::Bool(_) => Some("Boolean"),
        ExprKind::Null => Some("Null"),
        ExprKind::Object(_) => Some("Object"),
        ExprKind::Number(text) => Some(if text.bytes().any(|b| matches!(b, b'.' | b'e' | b'E')) {
            "Number"
        } else {
            "int"
        }),
        ExprKind::Unary { operand, .. } => match &operand.kind {
            ExprKind::Number(text) => {
                Some(if text.bytes().any(|b| matches!(b, b'.' | b'e' | b'E')) {
                    "Number"
                } else {
                    "int"
                })
            }
            _ => None,
        },
        _ => None,
    }
}

use super::walk::Walker;

impl Walker<'_, '_> {
    /// Literal-argument coercion errors on the arity-error path
    /// (`Context.coerce`, `Context.java:778,788`): the reference
    /// analysis emits the argument errors alongside the count
    /// error (`ConstantEvaluator.java:2182-2197`), but the Lint
    /// warnings (null/Boolean/negative-uint) never run on an
    /// errored unit, so only error-severity shapes fire here and
    /// only for literal arguments. Correct-count calls keep using
    /// the Resolver walk.
    pub(crate) fn check_literal_arg_coercions(&mut self, sig: &MethodSig, args: &[Expr]) {
        if !self.checks.strict {
            return;
        }
        for (index, arg) in args.iter().enumerate() {
            let Some(expected) = sig.params.get(index).map(String::as_str) else {
                break;
            };
            // Boolean targets are the Lint BadBool warning family
            // (`LintEvaluator.java:902`), never an error here; Lint
            // does not run on an errored unit.
            if expected == "*"
                || expected == "void"
                || expected == "Object"
                || expected == "Boolean"
            {
                continue;
            }
            let Some(actual) = literal_arg_type(arg) else {
                continue;
            };
            if actual == expected || actual == "Null" {
                continue;
            }
            let printed = printed_expected(expected);
            if actual == "Object" {
                self.checks.push(
                    arg.span,
                    format!(
                        "Implicit coercion of a value with static type Object to a possibly unrelated type {printed}."
                    ),
                    self.out,
                );
                continue;
            }
            if !matches!(actual, "String" | "int" | "Number" | "Boolean") {
                continue;
            }
            if is_numeric_ty(expected) && is_numeric_ty(actual) {
                continue;
            }
            self.checks.push(
                arg.span,
                format!(
                    "Implicit coercion of a value of type {actual} to an unrelated type {printed}."
                ),
                self.out,
            );
        }
    }
}
