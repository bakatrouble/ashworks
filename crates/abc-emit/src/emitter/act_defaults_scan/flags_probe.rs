//! `(has_filter, has_ternary)` flag probes (split from
//! `probes.rs` for the line cap).

use ash_asc_parser::ast as A;
use ash_asc_parser::visit::Visit;

/// `(has_filter, has_ternary)` probe for an expression, nested
/// function bodies excluded (former hand `expr_flags`).
#[derive(Default)]
pub(super) struct FlagsProbe {
    has_filter: bool,
    has_ternary: bool,
}

impl FlagsProbe {
    fn sel_filter(&mut self, k: &A::SelectorKind) {
        match k {
            A::SelectorKind::Filter(_) => self.has_filter = true,
            A::SelectorKind::Descendants(inner) | A::SelectorKind::NullCond(inner) => {
                self.sel_filter(inner);
            }
            A::SelectorKind::Computed(x) => {
                let mut inner = FlagsProbe::default();
                inner.visit_expr(x);
                if inner.has_filter {
                    self.has_filter = true;
                }
            }
            A::SelectorKind::Name(_)
            | A::SelectorKind::Qualified(_)
            | A::SelectorKind::ApplyType(_) => {}
        }
    }
}

impl<'ast> Visit<'ast> for FlagsProbe {
    fn visit_expr(&mut self, e: &'ast A::Expr) {
        match &e.kind {
            A::ExprKind::Conditional {
                cond,
                then_branch,
                else_branch,
            } => {
                self.has_ternary = true;
                self.visit_expr(cond);
                self.visit_expr(then_branch);
                self.visit_expr(else_branch);
            }
            A::ExprKind::Member { base, selector } => {
                self.visit_expr(base);
                self.sel_filter(&selector.kind);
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
            A::ExprKind::Call { callee, args } | A::ExprKind::New { callee, args } => {
                self.visit_expr(callee);
                for x in args {
                    self.visit_expr(x);
                }
            }
            A::ExprKind::PseudoCall { args, .. } => {
                for x in args {
                    self.visit_expr(x);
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
            A::ExprKind::As { value, .. }
            | A::ExprKind::Is { value, .. }
            | A::ExprKind::InstanceOf { value, .. } => self.visit_expr(value),
            A::ExprKind::Box(x)
            | A::ExprKind::ToObject(x)
            | A::ExprKind::Coerce { expr: x, .. } => self.visit_expr(x),
            A::ExprKind::Xml { root, .. } => {
                for x in root.holes() {
                    self.visit_expr(x);
                }
            }
            A::ExprKind::Qualified(q) => {
                if let Some(x) = &q.qualifier {
                    self.visit_expr(x);
                }
                if let Some(x) = &q.computed {
                    self.visit_expr(x);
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
            | A::ExprKind::Placeholder(_)
            | A::ExprKind::Error(_)
            | A::ExprKind::This
            | A::ExprKind::Super
            | A::ExprKind::Function(_)
            | A::ExprKind::Ident(_)
            | A::ExprKind::Iterator(_) => {}
        }
    }
}

pub(super) fn expr_flags(e: &A::Expr) -> (bool, bool) {
    let mut probe = FlagsProbe::default();
    probe.visit_expr(e);
    (probe.has_filter, probe.has_ternary)
}
