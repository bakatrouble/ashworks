// SPDX-License-Identifier: LGPL-3.0-or-later
//! Call-family lowering: calls, constructs and the `§§`
//! pseudo-calls, mirroring the token printer's callee/base
//! wrapping rules. AS3-only shapes with no AS2 AST node
//! (super forms, apply-type, descendants, filter) fall back
//! to raw text.

use ash_ast::as2::ast::{self as ast};

use super::Lower;
use super::names;
use crate::ir::shape::{self, Prec, WrapSide};
use crate::ir::{ExprKind, ExprRef};

impl Lower<'_> {
    /// Lowered call target: parenthesized when not primary
    /// (function references included).
    fn call_callee(&self, callee: &ExprRef) -> ast::Expr {
        let lowered = self.expr(callee);
        if (shape::precedence(callee) > Prec::Primary
            || matches!(callee.kind, ExprKind::FunctionRef { .. }))
            && !matches!(callee.kind, ExprKind::Comma(_))
        {
            Self::paren(lowered)
        } else {
            lowered
        }
    }

    /// Arguments lowered in order.
    fn args(&self, args: &[ExprRef]) -> Vec<ast::Expr> {
        args.iter().map(|arg| self.expr(arg)).collect()
    }

    /// `name(args)` pseudo-call expression.
    fn pseudo(name: &str, args: Vec<ast::Expr>) -> ast::Expr {
        ast::Expr::pseudo_call(name, args)
    }

    /// `§§pop()` or the resolved popped value (wrapped when
    /// not primary, as the token printer groups it).
    pub(super) fn pop_expr(&self, resolved: Option<&ExprRef>) -> ast::Expr {
        match resolved {
            Some(value) => {
                let lowered = self.expr(value);
                Self::wrap_lowered(value, lowered, Prec::Primary, WrapSide::Operand)
            }
            None => Self::pseudo("§§pop", Vec::new()),
        }
    }

    /// Call/construct/pseudo-call family dispatch.
    pub(super) fn call_family(&self, expr: &ExprRef) -> ast::Expr {
        match &expr.kind {
            ExprKind::Call { callee, args, .. } => {
                ast::Expr::call(self.call_callee(callee), self.args(args))
            }
            ExprKind::CallMethod {
                receiver,
                method,
                args,
            } => match names::member_field(self.base(receiver), method) {
                Some(callee) => ast::Expr::call(callee, self.args(args)),
                None => self.raw_expr(expr),
            },
            ExprKind::New { callee, args } => {
                if matches!(callee.kind, ExprKind::FunctionRef { .. }) {
                    // The token printer drops the arguments
                    // for a function-reference callee.
                    return self.raw_expr(expr);
                }
                let lowered = self.expr(callee);
                let callee_is_call = matches!(
                    callee.kind,
                    ExprKind::Call { .. }
                        | ExprKind::CallMethod { .. }
                        | ExprKind::SuperCall { .. }
                );
                let wrap = !matches!(callee.kind, ExprKind::GetDefByName { .. })
                    && (shape::precedence(callee) > Prec::Primary || callee_is_call)
                    && !matches!(callee.kind, ExprKind::Comma(_));
                ast::Expr::construct(
                    if wrap { Self::paren(lowered) } else { lowered },
                    self.args(args),
                )
            }
            ExprKind::GetDefByName {
                qualified,
                ns_prefix,
                name,
            } => self.get_def_by_name(*qualified, ns_prefix.as_deref(), name),
            ExprKind::FindProperty { name } => {
                Self::pseudo("§§findproperty", vec![self.expr(name)])
            }
            ExprKind::Next {
                value,
                index,
                obj,
                local_reg,
            } => match local_reg {
                Some(local) => self.expr(local),
                None => Self::pseudo(
                    if *value {
                        "§§nextvalue"
                    } else {
                        "§§nextname"
                    },
                    vec![self.expr(index), self.expr(obj)],
                ),
            },
            ExprKind::HasNext { obj, index } => {
                let operand = |value: &Option<ExprRef>| match value {
                    Some(v) => self.try_expr(v, "", false),
                    None => ast::Expr::ident("null"),
                };
                Self::pseudo("§§hasnext", vec![operand(obj), operand(index)])
            }
            ExprKind::CheckFilter { object } => {
                Self::pseudo("§§checkfilter", vec![self.expr(object)])
            }
            ExprKind::Swap => Self::pseudo("§§swap", Vec::new()),
            ExprKind::Pop(resolved, _) => self.pop_expr(resolved.as_ref()),
            // Super forms, apply-type, descendants and filter
            // have no AS2 AST node.
            _ => self.raw_expr(expr),
        }
    }

    /// `(getDefinitionByName(name))` construct (qualified
    /// `flash.utils.` prefix and namespace-prefix concat).
    fn get_def_by_name(
        &self,
        qualified: bool,
        ns_prefix: Option<&str>,
        name: &ExprRef,
    ) -> ast::Expr {
        let func = if qualified {
            names::name_expr("flash.utils.getDefinitionByName")
                .unwrap_or_else(|| ast::Expr::ident("flash.utils.getDefinitionByName"))
        } else {
            ast::Expr::ident("getDefinitionByName")
        };
        let name_lowered = self.expr(name);
        let arg = match ns_prefix {
            Some(prefix) if !prefix.is_empty() => ast::Expr::binary(
                ast::BinaryOperator::Add,
                ast::Expr::string(prefix),
                ast::Expr::binary(
                    ast::BinaryOperator::Add,
                    ast::Expr::string("."),
                    name_lowered,
                ),
            ),
            _ => name_lowered,
        };
        Self::paren(ast::Expr::call(func, vec![arg]))
    }
}
