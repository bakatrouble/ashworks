// SPDX-License-Identifier: LGPL-3.0-or-later
//! Tokens for literal/operator expression families.

use genco::quote;
use genco::tokens::static_literal;

use crate::flash::abc::avm2::model::string_avm2_item::escape_action_script_string;
use crate::flash::ecma::number_to_string;

use super::super::ops::{BinOp, UnOp};
use super::super::shape::{self, Prec, WrapSide};
use super::super::{Expr, ExprKind, ExprRef, Lit, ObjectPair, TypeExpr};
pub(super) use super::coerce::{display_convert, needs_coerce, set_value_inner};
use super::printer::Printer;
use super::syntax::{Syntax, Toks};

impl<S: Syntax> Printer<'_, S> {
    /// Escaped AS2/AS3 string literal. The text is already escaped
    /// by the AS escaper, so the quotes are plain leaves (genco
    /// `quoted` would escape a second time).
    pub(super) fn string_literal(text: &str) -> Toks<S> {
        let escaped = escape_action_script_string(text);
        quote!($(static_literal("\""))$escaped$(static_literal("\"")))
    }

    fn float_literal(value: f64) -> Toks<S> {
        let text = number_to_string(value);
        if value.is_finite() {
            quote!($text$(static_literal("f")))
        } else {
            quote!($text)
        }
    }

    pub(super) fn lit(lit: &Lit) -> Toks<S> {
        match lit {
            Lit::Null => quote!(null),
            Lit::Undefined => quote!(undefined),
            Lit::Bool(true) => quote!(true),
            Lit::Bool(false) => quote!(false),
            Lit::Int(_, display, _) => quote!($(&**display)),
            Lit::Number(value) => quote!($(number_to_string(*value))),
            Lit::Float(value) => Self::float_literal(f64::from(*value)),
            Lit::Decimal(text) => quote!($(&**text)),
            Lit::Str(text) => Self::string_literal(text),
            Lit::NaN | Lit::DecimalNaN => quote!(NaN),
            Lit::Float4(values) => {
                let parts: Vec<Toks<S>> = values
                    .iter()
                    .map(|part| Self::float_literal(f64::from(*part)))
                    .collect();
                S::call(&quote!(float4), &parts)
            }
        }
    }

    pub(super) fn binary(&self, op: BinOp, left: &ExprRef, right: &ExprRef) -> Toks<S> {
        let prec = shape::binop_prec(op);
        let left_t = Self::group_if(shape::wraps(left, prec, WrapSide::Left), self.expr(left));
        let right_t = Self::group_if(shape::wraps(right, prec, WrapSide::Right), self.expr(right));
        let op_text = op.text();
        quote!($left_t $op_text $right_t)
    }

    pub(super) fn unary(&self, op: UnOp, operand: &ExprRef) -> Toks<S> {
        let operand_t = self.expr(operand);
        let (prefix, wrapped_prefix) = match op {
            UnOp::PostInc => return S::postfix(&operand_t, "++"),
            UnOp::PostDec => return S::postfix(&operand_t, "--"),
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
            (true, true, _) => S::prefix(prefix, &operand_t),
            (true, false, _) => {
                let group = S::group(&operand_t);
                quote!($prefix$group)
            }
            (false, _, UnOp::TypeOf) => quote!($prefix $operand_t),
            (false, _, _) => quote!($prefix$operand_t),
        }
    }

    /// Whether a ternary operand needs its own parentheses.
    fn conditional_wrap(expr: &ExprRef) -> bool {
        let prec = shape::precedence(expr);
        prec >= Prec::Conditional && prec != Prec::None
    }

    pub(super) fn ternar(&self, cond: &ExprRef, then_: &ExprRef, else_: &ExprRef) -> Toks<S> {
        let cond_t = self.try_expr(cond, "Boolean", true);
        let then_t = self.expr(then_);
        let else_t = self.expr(else_);
        let (wrap_cond, wrap_then, wrap_else) = (
            Self::conditional_wrap(cond),
            Self::conditional_wrap(then_),
            Self::conditional_wrap(else_),
        );
        if wrap_cond && wrap_then && wrap_else {
            return S::conditional(&cond_t, &then_t, &else_t);
        }
        let cond_t = Self::group_if(wrap_cond, cond_t);
        let then_t = Self::group_if(wrap_then, then_t);
        let else_t = Self::group_if(wrap_else, else_t);
        quote!($cond_t ? $then_t : $else_t)
    }

    pub(super) fn comma(&self, items: &[ExprRef], parens: bool) -> Toks<S> {
        let children: Vec<Toks<S>> = items.iter().map(|item| self.expr(item)).collect();
        if children.is_empty() {
            Toks::new()
        } else if parens {
            S::comma(&children)
        } else {
            quote!($(for child in children join (, ) => $child))
        }
    }

    pub(super) fn object(&self, pairs: &[ObjectPair]) -> Toks<S> {
        let fields: Vec<(Toks<S>, Toks<S>)> = pairs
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
        S::object(&fields)
    }

    pub(super) fn temp(&self, expr: &Expr) -> Toks<S> {
        let ExprKind::Temp {
            index,
            value,
            dup_src,
            dup,
            set,
            declaration,
        } = &expr.kind
        else {
            return Toks::new();
        };
        let (index, dup_src, dup, set, declaration) = (*index, *dup_src, *dup, *set, *declaration);
        let value = value.as_ref();
        if set {
            // `SetTemporaryItem` in expression position:
            // declaration form (own flag or handle-pass
            // marked set) unwraps the temp chain like the
            // legacy dialect writer; plain form prints the
            // assignment with the value as-is.
            let declared = declaration || self.ctx.temp_declarations.contains(&index);
            if declared {
                let header_rc = super::super::temp_walk::temp_decl_header(self.ctx.dialect, index);
                let header: &str = &header_rc;
                let mut unwrapped: &ExprRef = match value {
                    Some(v) => v,
                    None => return quote!($header),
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
                quote!($header$(value_t))
            } else {
                let value_t: Toks<S> =
                    value.map_or_else(Toks::new, |v| self.try_expr(v, "", false));
                quote!(_temp_$index = $(value_t))
            }
        } else if index == 0 && (dup || dup_src) {
            let callee = if dup {
                quote!($(static_literal("§§dup")))
            } else {
                quote!($(static_literal("§§dupsrc")))
            };
            let args: Vec<Toks<S>> = value
                .map(|v| self.try_expr(v, "", false))
                .into_iter()
                .collect();
            S::call(&callee, &args)
        } else {
            quote!(_temp_$index)
        }
    }

    /// Display text for a declaration type (Java
    /// `TypeItem` printing: fully-qualified names in the
    /// print context's list shorten to the last segment).
    pub(super) fn declared_type_text(&self, ty: &TypeExpr) -> String {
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
    pub(super) fn strip_coerce(mut expr: &ExprRef) -> &ExprRef {
        while let ExprKind::Coerce { value, .. } | ExprKind::Convert { value, .. } = &expr.kind {
            expr = value;
        }
        expr
    }

    pub(super) fn assign_local(
        &self,
        reg: i32,
        value: Option<&ExprRef>,
        compound: Option<(&str, Option<&ExprRef>)>,
        ty: Option<&TypeExpr>,
        hide_value: bool,
        declared: bool,
    ) -> Toks<S> {
        let name = self.ctx.reg_name(reg);
        if declared {
            // `DeclarationAvm2Item` SetLocal form: `var
            // name:ty = value` (value via set-coerce elision).
            let ty_owned = ty.map(|t| self.declared_type_text(t));
            let ty_text = ty_owned.as_deref();
            // Compound declarations print the full form
            // (`var s:ty = s + rhs`), matching legacy
            // Declaration printing of compound set-locals.
            let child = match (value, compound) {
                // Current-path compound set-local whose
                // Current-path compound: full form. Nested
                // copies (value None) fall through var-only.
                (Some(v), Some((op, Some(compound_value))))
                    if Self::strip_coerce(v) == compound_value =>
                {
                    let rhs = self.expr(compound_value);
                    let additive = matches!(
                        compound_value.kind,
                        ExprKind::Binary {
                            op: crate::ir::BinOp::Add
                                | crate::ir::BinOp::Sub
                                | crate::ir::BinOp::StringAdd,
                            ..
                        }
                    );
                    let name_ref = name.as_str();
                    Some(if additive {
                        quote!($name_ref $op ($rhs))
                    } else {
                        quote!($name_ref $op $rhs)
                    })
                }
                (Some(v), _) => Some(self.expr(set_value_inner(v, ty))),
                (None, _) => None,
            };
            match (ty_text, child) {
                (Some(t), Some(c)) => quote!(var $name:$t = $c),
                (Some(t), None) => quote!(var $name:$t),
                (None, Some(c)) => quote!(var $name = $c),
                (None, None) => quote!(var $name),
            }
        } else if hide_value {
            quote!($name)
        } else if let Some((op, compound_value)) = compound {
            let child = compound_value.map_or_else(Toks::new, |v| self.expr(v));
            quote!($name $op= $child)
        } else {
            let child = value.map_or_else(Toks::new, |v| self.expr(set_value_inner(v, ty)));
            quote!($name = $child)
        }
    }

    /// Declared slot/property assignment (`DeclarationAvm2Item`
    /// SetSlot/SetProperty forms: `var name:ty = value`; the
    /// name is the slot display or the resolved member name).
    pub(super) fn declared_assign(
        &self,
        target: &ExprRef,
        value: Option<&ExprRef>,
        compound: Option<(&str, Option<&ExprRef>)>,
        ty: Option<&TypeExpr>,
    ) -> Toks<S> {
        let name_t = match &target.kind {
            ExprKind::Slot { display, .. } => quote!($(&**display)),
            ExprKind::Member {
                eval_name: Some(name),
                ..
            }
            | ExprKind::Member { display: name, .. } => quote!($(&**name)),
            _ => self.expr(target),
        };
        let ty_owned = ty.map(|t| self.declared_type_text(t));
        let ty_text = ty_owned.as_deref();
        // Compound declarations print the full form.
        let child = match (value, compound) {
            (Some(v), Some((op, Some(compound_value))))
                if Self::strip_coerce(v) == compound_value =>
            {
                let rhs = self.expr(compound_value);
                let additive = matches!(
                    compound_value.kind,
                    ExprKind::Binary {
                        op: crate::ir::BinOp::Add
                            | crate::ir::BinOp::Sub
                            | crate::ir::BinOp::StringAdd,
                        ..
                    }
                );
                let name_again = name_t.clone();
                Some(if additive {
                    quote!($name_again $op ($rhs))
                } else {
                    quote!($name_again $op $rhs)
                })
            }
            (Some(v), _) => Some(self.expr(set_value_inner(v, ty))),
            (None, _) => None,
        };
        match (ty_text, child) {
            (Some(t), Some(c)) => quote!(var $(name_t):$t = $c),
            (Some(t), None) => quote!(var $(name_t):$t),
            (None, Some(c)) => quote!(var $(name_t) = $c),
            (None, None) => quote!(var $(name_t)),
        }
    }

    /// ` = value` / ` op= value` after an assignment target.
    pub(super) fn assign_tail(
        &self,
        value: Option<&ExprRef>,
        compound: Option<&str>,
        ty: Option<&TypeExpr>,
    ) -> Toks<S> {
        let space = static_literal(" ");
        if let Some(op) = compound {
            let child = value.map_or_else(Toks::new, |v| self.expr(v));
            quote!($space$op= $child)
        } else {
            let child = value.map_or_else(Toks::new, |v| self.expr(set_value_inner(v, ty)));
            quote!($space= $child)
        }
    }

    pub(super) fn inc_amt(
        &self,
        value: &ExprRef,
        increment: bool,
        integer: bool,
        value_is_int: bool,
    ) -> Toks<S> {
        let value_t = self.expr(value);
        let op = if increment { "+" } else { "-" };
        let sum: Toks<S> = if integer && !value_is_int {
            let int_value = S::call(&quote!(int), &[value_t]);
            quote!($int_value $op 1)
        } else {
            let value_t = Self::group_if(shape::precedence(value) > Prec::Additive, value_t);
            quote!($value_t $op 1)
        };
        if integer {
            S::call(&quote!(int), &[sum])
        } else {
            sum
        }
    }
}
