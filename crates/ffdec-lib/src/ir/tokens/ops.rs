// SPDX-License-Identifier: LGPL-3.0-or-later
//! Text for literal/operator expression families.

use crate::flash::ecma::number_to_string;

use super::super::ops::{BinOp, UnOp};
use super::super::shape::{self, Prec, WrapSide};
use super::super::{Expr, ExprKind, ExprRef, Lit, ObjectPair, TypeExpr};
pub(super) use super::coerce::{display_convert, needs_coerce};
use super::printer::Printer;

impl Printer<'_> {
    /// `"..."` AS3 string literal (genco `write_quoted`
    /// escape spellings: control chars as `\u00xx`,
    /// U+2028/U+2029 escaped, no `\'` escape).
    pub(super) fn string_literal(text: &str) -> String {
        let mut out = String::with_capacity(text.len() + 2);
        out.push('"');
        for ch in text.chars() {
            match ch {
                '"' => out.push_str("\\\""),
                '\\' => out.push_str("\\\\"),
                '\n' => out.push_str("\\n"),
                '\r' => out.push_str("\\r"),
                '\t' => out.push_str("\\t"),
                '\u{08}' => out.push_str("\\b"),
                '\u{0c}' => out.push_str("\\f"),
                c if c.is_control() => {
                    use std::fmt::Write as _;
                    let _ = write!(out, "\\u{:04x}", u32::from(c));
                }
                '\u{2028}' => out.push_str("\\u2028"),
                '\u{2029}' => out.push_str("\\u2029"),
                c => out.push(c),
            }
        }
        out.push('"');
        out
    }

    fn float_literal(value: f64) -> String {
        if value.is_finite() {
            format!("{}f", number_to_string(value))
        } else {
            number_to_string(value)
        }
    }

    pub(super) fn lit(lit: &Lit) -> String {
        match lit {
            Lit::Null => "null".to_string(),
            Lit::Undefined => "undefined".to_string(),
            Lit::Bool(true) => "true".to_string(),
            Lit::Bool(false) => "false".to_string(),
            Lit::Int(_, display, _) => display.to_string(),
            Lit::Number(value) => number_to_string(*value),
            Lit::Float(value) => Self::float_literal(f64::from(*value)),
            Lit::Decimal(text) => text.to_string(),
            Lit::Str(text) => Self::string_literal(text),
            Lit::NaN | Lit::DecimalNaN => "NaN".to_string(),
            Lit::Float4(values) => {
                let parts: Vec<String> = values
                    .iter()
                    .map(|part| Self::float_literal(f64::from(*part)))
                    .collect();
                Self::call_text("float4", &parts)
            }
        }
    }

    pub(super) fn binary(&self, op: BinOp, left: &ExprRef, right: &ExprRef) -> String {
        let prec = shape::binop_prec(op);
        let left_t = Self::group_if(shape::wraps(left, prec, WrapSide::Left), self.expr(left));
        let right_t = Self::group_if(shape::wraps(right, prec, WrapSide::Right), self.expr(right));
        let op_text = op.text();
        format!("{left_t} {op_text} {right_t}")
    }

    pub(super) fn unary(&self, op: UnOp, operand: &ExprRef) -> String {
        let operand_t = self.expr(operand);
        let (prefix, wrapped_prefix) = match op {
            UnOp::PostInc => return Self::postfix_text(&operand_t, "++"),
            UnOp::PostDec => return Self::postfix_text(&operand_t, "--"),
            UnOp::Neg => ("-", true),
            UnOp::Plus => ("+", true),
            UnOp::Not => ("!", true),
            UnOp::BitNot => ("~", true),
            UnOp::TypeOf => ("typeof", true),
            UnOp::PreInc => ("++", false),
            UnOp::PreDec => ("--", false),
        };
        let wrap = shape::wraps(operand, Prec::Unary, WrapSide::Operand);
        match (wrap, wrapped_prefix, op) {
            (true, true, _) => Self::prefix_text(prefix, &operand_t),
            (true, false, _) => format!("{prefix}({operand_t})"),
            (false, _, UnOp::TypeOf) => format!("{prefix} {operand_t}"),
            (false, _, _) => format!("{prefix}{operand_t}"),
        }
    }

    /// Whether a ternary operand needs its own parentheses.
    fn conditional_wrap(expr: &ExprRef) -> bool {
        let prec = shape::precedence(expr);
        prec >= Prec::Conditional && prec != Prec::None
    }

    pub(super) fn ternar(&self, cond: &ExprRef, then_: &ExprRef, else_: &ExprRef) -> String {
        let cond_t = self.try_expr(cond, "Boolean", true);
        let then_t = self.expr(then_);
        let else_t = self.expr(else_);
        let (wrap_cond, wrap_then, wrap_else) = (
            Self::conditional_wrap(cond),
            Self::conditional_wrap(then_),
            Self::conditional_wrap(else_),
        );
        if wrap_cond && wrap_then && wrap_else {
            return Self::conditional_text(&cond_t, &then_t, &else_t);
        }
        let cond_t = Self::group_if(wrap_cond, cond_t);
        let then_t = Self::group_if(wrap_then, then_t);
        let else_t = Self::group_if(wrap_else, else_t);
        format!("{cond_t} ? {then_t} : {else_t}")
    }

    pub(super) fn comma(&self, items: &[ExprRef], parens: bool) -> String {
        let children: Vec<String> = items.iter().map(|item| self.expr(item)).collect();
        if children.is_empty() {
            String::new()
        } else if parens {
            Self::comma_text(&children)
        } else {
            children.join(", ")
        }
    }

    pub(super) fn object(&self, pairs: &[ObjectPair]) -> String {
        let fields: Vec<(String, String)> = pairs
            .iter()
            .map(|pair| {
                let name = Self::group_if(pair.name_paren, self.expr(&pair.name));
                let value = Self::group_if(
                    matches!(pair.value.kind, ExprKind::Conditional { .. }),
                    self.expr(&pair.value),
                );
                (name, value)
            })
            .collect();
        Self::object_text(&fields)
    }

    pub(super) fn temp(&self, expr: &Expr) -> String {
        let ExprKind::Temp {
            index,
            value,
            dup_src,
            dup,
            set,
            declaration,
        } = &expr.kind
        else {
            return String::new();
        };
        let (index, dup_src, dup, set, declaration) = (*index, *dup_src, *dup, *set, *declaration);
        let value = value.as_ref();
        if set {
            // `SetTemporaryItem` in expression position:
            // declaration form (own flag only; the handle
            // pass declares via stmt-level copies) unwraps
            // the temp chain; plain form is the assignment.
            let declared = declaration;
            if declared {
                let header_rc = super::super::temp_walk::temp_decl_header(self.ctx.dialect, index);
                let header: &str = &header_rc;
                let mut unwrapped: &ExprRef = match value {
                    Some(v) => v,
                    None => return header.to_string(),
                };
                loop {
                    match &unwrapped.kind {
                        ExprKind::Temp {
                            index: idx,
                            value: Some(inner),
                            ..
                        } if *idx == index => unwrapped = inner,
                        _ => break,
                    }
                }
                let value_t = self.try_expr(unwrapped, "", false);
                format!("{header}{value_t}")
            } else {
                let value_t: String =
                    value.map_or_else(String::new, |v| self.try_expr(v, "", false));
                format!("_temp_{index} = {value_t}")
            }
        } else if index == 0 && (dup || dup_src) {
            let callee_name = if dup { "§§dup" } else { "§§dupsrc" };
            let args: Vec<String> = value
                .map(|v| self.try_expr(v, "", false))
                .into_iter()
                .collect();
            Self::call_text(callee_name, &args)
        } else {
            format!("_temp_{index}")
        }
    }

    /// Display text for a declaration type (Java
    /// `TypeItem` printing: fully-qualified names in the
    /// print context's list shorten to the last segment).
    pub(crate) fn declared_type_text(&self, ty: &TypeExpr) -> String {
        // Java `TypeItem.appendTo` (TypeItem.java:168) via
        // the shared `print_type_text` helper.
        fn shorten(ctx_fqn: &[crate::graph::dotted_chain::DottedChain], name: &str) -> String {
            let dotted = name.replace("::", ".");
            let dotted = dotted.trim_end_matches('.');
            let chain = crate::graph::dotted_chain::DottedChain::parse_no_suffix(Some(dotted));
            let mut used: std::collections::HashSet<String> = std::collections::HashSet::new();
            crate::flash::identifiers_deobfuscation::print::print_type_text(
                &mut used, None, true, &chain, ctx_fqn,
            )
        }
        let name = ty.as_str();
        // UNKNOWN prints unbounded (Java `AVM2Code.java:2309`).
        if name.contains("--UNKNOWN--") {
            return "*".to_string();
        }
        if let Some(open) = name.find('<')
            && name.ends_with('>')
        {
            let inner = &name[open + 1..name.len() - 1];
            let head = &name[..open];
            let sep = if head.ends_with('.') { "." } else { "" };
            return format!(
                "{}{}<{}>",
                shorten(&self.ctx.fully_qualified_names, head),
                sep,
                shorten(&self.ctx.fully_qualified_names, inner)
            );
        }
        shorten(&self.ctx.fully_qualified_names, name)
    }

    /// Uncoerced inner expression (coerce/convert layers).
    pub(crate) fn strip_coerce(mut expr: &ExprRef) -> &ExprRef {
        while let ExprKind::Coerce { value, .. } | ExprKind::Convert { value, .. } = &expr.kind {
            expr = value;
        }
        expr
    }
}
