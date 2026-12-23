// SPDX-License-Identifier: LGPL-3.0-or-later
//! Text for assignment forms (declared locals,
//! declared slot/property assignments, increment
//! amounts); split from `ops` for the layout limit.

use super::super::shape::{self, Prec};
use super::super::{ExprKind, ExprRef, TypeExpr};
use super::coerce::set_value_inner;
use super::printer::Printer;

impl Printer<'_> {
    pub(super) fn assign_local(
        &self,
        reg: i32,
        value: Option<&ExprRef>,
        compound: Option<(&str, Option<&ExprRef>)>,
        ty: Option<&TypeExpr>,
        hide_value: bool,
        declared: bool,
    ) -> String {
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
                        format!("{name_ref} {op} ({rhs})")
                    } else {
                        format!("{name_ref} {op} {rhs}")
                    })
                }
                (Some(v), _) => Some(self.expr(set_value_inner(v, ty))),
                (None, _) => None,
            };
            match (ty_text, child) {
                (Some(t), Some(c)) => format!("var {name}:{t} = {c}"),
                (Some(t), None) => format!("var {name}:{t}"),
                (None, Some(c)) => format!("var {name} = {c}"),
                (None, None) => format!("var {name}"),
            }
        } else if hide_value {
            name
        } else if let Some((op, compound_value)) = compound {
            let child = compound_value.map_or_else(String::new, |v| self.expr(v));
            format!("{name} {op}= {child}")
        } else {
            let child = value.map_or_else(String::new, |v| self.expr(set_value_inner(v, ty)));
            format!("{name} = {child}")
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
    ) -> String {
        let name_t = match &target.kind {
            ExprKind::Slot { display, .. } => display.to_string(),
            ExprKind::Member {
                eval_name: Some(name),
                ..
            }
            | ExprKind::Member { display: name, .. } => name.to_string(),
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
                    format!("{name_again} {op} ({rhs})")
                } else {
                    format!("{name_again} {op} {rhs}")
                })
            }
            (Some(v), _) => Some(self.expr(set_value_inner(v, ty))),
            (None, _) => None,
        };
        match (ty_text, child) {
            (Some(t), Some(c)) => format!("var {name_t}:{t} = {c}"),
            (Some(t), None) => format!("var {name_t}:{t}"),
            (None, Some(c)) => format!("var {name_t} = {c}"),
            (None, None) => format!("var {name_t}"),
        }
    }

    /// ` = value` / ` op= value` after an assignment target.
    pub(super) fn assign_tail(
        &self,
        value: Option<&ExprRef>,
        compound: Option<&str>,
        ty: Option<&TypeExpr>,
    ) -> String {
        if let Some(op) = compound {
            let child = value.map_or_else(String::new, |v| self.expr(v));
            format!(" {op}= {child}")
        } else {
            let child = value.map_or_else(String::new, |v| self.expr(set_value_inner(v, ty)));
            format!(" = {child}")
        }
    }

    pub(super) fn inc_amt(
        &self,
        value: &ExprRef,
        increment: bool,
        integer: bool,
        value_is_int: bool,
    ) -> String {
        let value_t = self.expr(value);
        let op = if increment {
            crate::ir::BinOp::Add.text()
        } else {
            crate::ir::BinOp::Sub.text()
        };
        let sum: String = if integer && !value_is_int {
            let int_value = Self::call_text("int", &[value_t]);
            format!("{int_value} {op} 1")
        } else {
            let value_t = Self::group_if(shape::precedence(value) > Prec::Additive, value_t);
            format!("{value_t} {op} 1")
        };
        if integer {
            Self::call_text("int", &[sum])
        } else {
            sum
        }
    }
}
