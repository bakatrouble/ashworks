//! Expression probes for the hoisted-var scan: branch constructs
//! and filter selectors inside an expression.

use ash_asc_parser::ast as A;
use ash_asc_parser::visit::Visit;

/// Expression probe: does `e` contain a branch construct (ternary
/// or `&&`/`||`) outside nested function bodies?
#[derive(Default)]
struct BranchProbe {
    found: bool,
}

impl<'ast> Visit<'ast> for BranchProbe {
    #[expect(
        clippy::match_same_arms,
        clippy::cognitive_complexity,
        reason = "per-kind child iteration; arms differ in destructure only"
    )]
    fn visit_expr(&mut self, e: &'ast A::Expr) {
        if self.found {
            return;
        }
        match &e.kind {
            A::ExprKind::Conditional { .. } => self.found = true,
            A::ExprKind::Binary { op, left, right } => {
                if matches!(op, A::BinOp::And | A::BinOp::Or) {
                    self.found = true;
                } else {
                    self.visit_expr(left);
                    self.visit_expr(right);
                }
            }
            A::ExprKind::Array(items) | A::ExprKind::Paren(items) => {
                for x in items {
                    self.visit_expr(x);
                }
            }
            A::ExprKind::Object(fields) => {
                for (_, v) in fields {
                    self.visit_expr(v);
                }
            }
            A::ExprKind::Vector { items, .. } => {
                for x in items {
                    self.visit_expr(x);
                }
            }
            A::ExprKind::Member { base, selector } => {
                self.visit_expr(base);
                match &selector.kind {
                    A::SelectorKind::Computed(x) => self.visit_expr(x),
                    A::SelectorKind::Filter(es) => {
                        for x in es {
                            self.visit_expr(x);
                        }
                    }
                    A::SelectorKind::Descendants(inner) => match &**inner {
                        A::SelectorKind::Computed(x) => self.visit_expr(x),
                        A::SelectorKind::Filter(es) => {
                            for x in es {
                                self.visit_expr(x);
                            }
                        }
                        _ => {}
                    },
                    _ => {}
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
            A::ExprKind::Unary { operand, .. }
            | A::ExprKind::Delete(operand)
            | A::ExprKind::Void(operand) => self.visit_expr(operand),
            A::ExprKind::As { value, .. }
            | A::ExprKind::Is { value, .. }
            | A::ExprKind::InstanceOf { value, .. } => self.visit_expr(value),
            A::ExprKind::Box(x)
            | A::ExprKind::ToObject(x)
            | A::ExprKind::Coerce { expr: x, .. } => self.visit_expr(x),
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
            | A::ExprKind::Function(_)
            | A::ExprKind::Ident(_)
            | A::ExprKind::Qualified(_)
            | A::ExprKind::Iterator(_) => {}
        }
    }
}

pub(super) fn contains_branch(e: &A::Expr) -> bool {
    let mut probe = BranchProbe::default();
    probe.visit_expr(e);
    probe.found
}

/// Expression probe: does `e` contain a filter selector on a member
/// chain rooted in `e`? (Selector sub-expressions other than the base
/// chain are not descended.)
#[derive(Default)]
struct FilterProbe {
    found: bool,
}

impl<'ast> Visit<'ast> for FilterProbe {
    fn visit_expr(&mut self, e: &'ast A::Expr) {
        if self.found {
            return;
        }
        match &e.kind {
            A::ExprKind::Member { base, selector } => {
                if matches!(selector.kind, A::SelectorKind::Filter(_)) {
                    self.found = true;
                } else {
                    self.visit_expr(base);
                }
            }
            A::ExprKind::Array(items) | A::ExprKind::Paren(items) => {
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
            | A::ExprKind::Coerce { expr: x, .. } => self.visit_expr(x),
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
            | A::ExprKind::Function(_)
            | A::ExprKind::Ident(_)
            | A::ExprKind::Qualified(_)
            | A::ExprKind::Vector { .. }
            | A::ExprKind::Iterator(_) => {}
        }
    }
}

pub(super) fn contains_filter_expr(e: &A::Expr) -> bool {
    let mut probe = FilterProbe::default();
    probe.visit_expr(e);
    probe.found
}
