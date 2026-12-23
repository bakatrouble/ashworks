//! Expression traversal for the `Visit` walker in
//! `lint_walk` (split out for the 400-line cap; same
//! `AstLinter` type): `expr_entry` is the body of
//! `visit_expr`, factored so the trait impl fits one file.
//! Child dispatch still goes through `Visit` methods, so
//! overrides compose exactly as in the hand walker.

use crate::lint_ast::{AstLinter, Ctx};
use crate::lint_checks;
use ash_asc_parser::ast::{Expr, ExprKind};
use ash_asc_parser::visit::Visit;

impl AstLinter<'_> {
    #[expect(
        clippy::too_many_lines,
        reason = "one arm per expression kind mirroring the hand walker"
    )]
    pub(crate) fn expr_entry(&mut self, expr: &Expr) {
        match &expr.kind {
            ExprKind::Null
            | ExprKind::Bool(_)
            | ExprKind::Number(_)
            | ExprKind::Str(_)
            | ExprKind::Regex { .. }
            | ExprKind::Ident(_)
            | ExprKind::Undefined
            | ExprKind::NaN
            | ExprKind::DecimalNaN
            | ExprKind::Decimal(_)
            | ExprKind::RawText(_)
            | ExprKind::Placeholder(_)
            | ExprKind::This
            | ExprKind::Super
            | ExprKind::Error(_) => {}
            ExprKind::PseudoCall { args, .. } => {
                for arg in args {
                    self.visit_expr(arg);
                }
            }
            ExprKind::Xml { root, .. } => {
                for hole in root.holes() {
                    self.visit_expr(hole);
                }
            }
            ExprKind::Vector { items, .. } | ExprKind::Array(items) | ExprKind::Paren(items) => {
                for item in items {
                    self.visit_expr(item);
                }
            }
            ExprKind::Void(inner) => {
                lint_checks::check_void(self.opts, self.out, self.suppressions, expr);
                self.visit_expr(inner);
            }
            ExprKind::Box(inner)
            | ExprKind::ToObject(inner)
            | ExprKind::Delete(inner)
            | ExprKind::Coerce { expr: inner, .. } => self.visit_expr(inner),
            ExprKind::Iterator(iter) => {
                self.visit_expr(&iter.object);
                self.visit_expr(&iter.index);
            }
            ExprKind::Object(fields) => {
                lint_checks::check_object(
                    self.opts,
                    self.out,
                    self.suppressions,
                    self.toks,
                    self.src,
                    expr,
                    fields,
                );
                for (_, value) in fields {
                    self.visit_expr(value);
                }
            }
            // Function literals are not definitions: the
            // definition-gated checks stay off, exactly as
            // the hand walker's `definition = false` path.
            ExprKind::Function(def) => self.function_entry(def, false, Ctx::nested()),
            ExprKind::Member { base, selector } => {
                self.visit_expr(base);
                self.visit_selector(selector);
            }
            ExprKind::Qualified(q) => self.visit_qualified(q),
            ExprKind::Call { callee, args } => {
                self.call_like(callee, args, true);
            }
            ExprKind::New { callee, args } => {
                self.call_like(callee, args, false);
            }
            ExprKind::Assign { target, value, .. } => {
                self.visit_expr(target);
                self.visit_expr(value);
            }
            ExprKind::Binary { op, left, right } => {
                lint_checks::check_binary(
                    self.opts,
                    self.out,
                    self.suppressions,
                    self.toks,
                    *op,
                    left,
                    right,
                );
                self.visit_expr(left);
                self.visit_expr(right);
            }
            ExprKind::Unary { operand, .. } => self.visit_expr(operand),
            ExprKind::Conditional {
                cond,
                then_branch,
                else_branch,
            } => {
                self.visit_expr(cond);
                self.visit_expr(then_branch);
                self.visit_expr(else_branch);
            }
            ExprKind::As { value, .. } => self.visit_expr(value),
            ExprKind::Is { value, .. } | ExprKind::InstanceOf { value, .. } => {
                lint_checks::check_unsafe_negation(
                    self.opts,
                    self.out,
                    self.suppressions,
                    expr.span,
                    value,
                );
                self.visit_expr(value);
            }
        }
    }

    fn call_like(&mut self, callee: &Expr, args: &[Expr], is_call: bool) {
        if is_call {
            lint_checks::check_trace(self.opts, self.out, self.suppressions, callee);
            self.check_string_event(callee, args);
            self.check_constructor_dispatch(callee);
        }
        self.visit_expr(callee);
        for arg in args {
            self.visit_expr(arg);
        }
    }
}
