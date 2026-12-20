//! Expression arm of the stickiness scan (split from
//! `mod.rs` for the line cap; inherent entry so the `Visit`
//! impl in the parent module stays one delegate).

use ash_asc_parser::ast as A;
use ash_asc_parser::visit::Visit as _;

use super::StickyScan;

impl StickyScan {
    pub(super) fn expr_entry(&mut self, e: &A::Expr) {
        match &e.kind {
            A::ExprKind::Ident(name) => {
                if name == "arguments" {
                    self.acc = true;
                }
            }
            A::ExprKind::Function(f) => {
                let saved = self.acc;
                self.visit_function_def(f);
                self.acc = saved;
            }
            A::ExprKind::Array(items)
            | A::ExprKind::Paren(items)
            | A::ExprKind::Vector { items, .. } => {
                for x in items {
                    self.visit_expr(x);
                }
            }
            A::ExprKind::Object(fields) => {
                for (_, v) in fields {
                    self.visit_expr(v);
                }
            }
            A::ExprKind::Member { base, selector } => {
                self.visit_expr(base);
                self.walk_selector(&selector.kind);
            }
            A::ExprKind::Qualified(q) => {
                if q.name.as_deref() == Some("arguments") {
                    self.acc = true;
                }
                if let Some(x) = &q.qualifier {
                    self.visit_expr(x);
                }
                if let Some(k) = &q.computed {
                    self.visit_expr(k);
                }
            }
            A::ExprKind::Call { callee, args } | A::ExprKind::New { callee, args } => {
                self.visit_expr(callee);
                for a in args {
                    self.visit_expr(a);
                }
            }
            A::ExprKind::PseudoCall { args, .. } => {
                for a in args {
                    self.visit_expr(a);
                }
            }
            A::ExprKind::Assign { target, value, .. } => {
                self.visit_expr(target);
                self.visit_expr(value);
            }
            A::ExprKind::Binary { left, right, .. } => {
                self.visit_expr(left);
                self.visit_expr(right);
            }
            A::ExprKind::Unary { operand, .. }
            | A::ExprKind::Delete(operand)
            | A::ExprKind::Void(operand) => self.visit_expr(operand),
            A::ExprKind::Conditional {
                cond,
                then_branch,
                else_branch,
            } => {
                self.visit_expr(cond);
                self.visit_expr(then_branch);
                self.visit_expr(else_branch);
            }
            A::ExprKind::As { value, .. }
            | A::ExprKind::Is { value, .. }
            | A::ExprKind::InstanceOf { value, .. } => self.visit_expr(value),
            A::ExprKind::Box(x)
            | A::ExprKind::ToObject(x)
            | A::ExprKind::Coerce { expr: x, .. } => {
                self.visit_expr(x);
            }
            A::ExprKind::Xml { parts, .. } => {
                for p in parts {
                    if let A::XmlPart::Expr(x) = p {
                        self.visit_expr(x);
                    }
                }
            }
            A::ExprKind::Null
            | A::ExprKind::Bool(_)
            | A::ExprKind::Number(_)
            | A::ExprKind::Str(_)
            | A::ExprKind::Regex { .. }
            | A::ExprKind::Undefined
            | A::ExprKind::NaN
            | A::ExprKind::DecimalNaN
            | A::ExprKind::Decimal(_)
            | A::ExprKind::RawText(_)
            | A::ExprKind::Error(_)
            | A::ExprKind::This
            | A::ExprKind::Super
            | A::ExprKind::Iterator(_) => {}
        }
    }
}
