//! Semantics: expression arm of the coercion visitor (split from
//! `coerce_stmt.rs` for the line cap; inherent helpers for
//! `CoerceVisitor`, whose `Visit` impl delegates here).

use super::coerce_stmt::CoerceVisitor;
use ash_asc_parser::ast::{Expr, ExprKind, SelectorKind};
use ash_asc_parser::visit::Visit;

impl CoerceVisitor<'_, '_> {
    #[expect(
        clippy::too_many_lines,
        reason = "one arm per expression kind mirroring the ConstantEvaluator walk"
    )]
    pub(crate) fn walk_expr_by_kind(&mut self, node: &Expr) {
        match &node.kind {
            ExprKind::Null
            | ExprKind::Bool(_)
            | ExprKind::Number(_)
            | ExprKind::Str(_)
            | ExprKind::Regex { .. }
            | ExprKind::Error(_)
            | ExprKind::Undefined
            | ExprKind::NaN
            | ExprKind::DecimalNaN
            | ExprKind::Decimal(_)
            | ExprKind::Placeholder(_)
            | ExprKind::This
            | ExprKind::Super
            | ExprKind::Ident(_)
            | ExprKind::Qualified(_) => {}
            // Pseudo-call args still collect/coerce-check; the §§
            // name itself is not a callee use.
            ExprKind::PseudoCall { args, .. } => {
                for arg in args {
                    self.visit_expr(arg);
                }
            }
            ExprKind::Xml { root, .. } => {
                for inner in root.holes() {
                    self.visit_expr(inner);
                }
            }
            ExprKind::Vector { items, .. } | ExprKind::Paren(items) | ExprKind::Array(items) => {
                for item in items {
                    self.visit_expr(item);
                }
            }
            ExprKind::Box(inner)
            | ExprKind::ToObject(inner)
            | ExprKind::Delete(inner)
            | ExprKind::Void(inner)
            | ExprKind::Unary { operand: inner, .. }
            | ExprKind::Coerce { expr: inner, .. } => self.visit_expr(inner),
            ExprKind::Iterator(it) => {
                self.visit_expr(&it.object);
                self.visit_expr(&it.index);
            }
            ExprKind::Object(fields) => {
                for (_, value) in fields {
                    self.visit_expr(value);
                }
            }
            ExprKind::Function(f) => self.visit_function_def(f),
            ExprKind::Member { base, selector } => {
                self.visit_expr(base);
                if let SelectorKind::Computed(inner) = &selector.kind {
                    self.visit_expr(inner);
                }
            }
            ExprKind::Call { callee, args } => {
                self.visit_expr(callee);
                for arg in args {
                    self.visit_expr(arg);
                }
                self.resolver.coerce_call_arguments(
                    self.file,
                    &mut self.state,
                    callee,
                    args,
                    false,
                );
            }
            ExprKind::New { callee, args } => {
                self.visit_expr(callee);
                for arg in args {
                    self.visit_expr(arg);
                }
                self.resolver
                    .coerce_call_arguments(self.file, &mut self.state, callee, args, true);
            }
            ExprKind::Assign { target, value, op } => {
                self.visit_expr(target);
                self.visit_expr(value);
                if *op == ash_asc_parser::ast::AssignOp::Eq
                    && self.state.with_depth == 0
                    && let Some(expected) = self.resolver.target_type(target, &self.state)
                    && let Some(actual) = self.resolver.infer_type(value, &self.state)
                {
                    let fresh_new = matches!(value.kind, ExprKind::New { .. });
                    self.resolver.coerce_diag_at(
                        self.file, &expected, &actual, value.span, false, fresh_new,
                    );
                }
            }
            ExprKind::Binary { op, left, right } => {
                self.visit_expr(left);
                self.visit_expr(right);
                self.resolver.check_comparison_null(
                    self.file,
                    &self.state,
                    *op,
                    left,
                    right,
                    node.span,
                );
                // `ConstantEvaluator` pre-coerces both operands to the
                // numeric type for arithmetic/bitwise/shift operators
                // (`ConstantEvaluator.java:1683-1812`); `+` and the
                // comparisons/logical operators do not.
                if matches!(
                    op,
                    ash_asc_parser::ast::BinOp::Mul
                        | ash_asc_parser::ast::BinOp::Div
                        | ash_asc_parser::ast::BinOp::Mod
                        | ash_asc_parser::ast::BinOp::Sub
                        | ash_asc_parser::ast::BinOp::BitOr
                        | ash_asc_parser::ast::BinOp::BitXor
                        | ash_asc_parser::ast::BinOp::BitAnd
                        | ash_asc_parser::ast::BinOp::Shl
                        | ash_asc_parser::ast::BinOp::Shr
                        | ash_asc_parser::ast::BinOp::ShrU
                ) {
                    self.resolver
                        .check_operand_number(self.file, left, &self.state);
                    self.resolver
                        .check_operand_number(self.file, right, &self.state);
                }
            }
            ExprKind::Conditional {
                cond,
                then_branch,
                else_branch,
            } => {
                self.visit_expr(cond);
                self.visit_expr(then_branch);
                self.visit_expr(else_branch);
            }
            ExprKind::As { value, .. }
            | ExprKind::Is { value, .. }
            | ExprKind::InstanceOf { value, .. } => self.visit_expr(value),
        }
    }
}
