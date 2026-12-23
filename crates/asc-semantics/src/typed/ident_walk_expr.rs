//! Expression walks for the per-point ident walker.

use ash_asc_parser::ast as A;

use crate::typed::ident_walk::Walker;

impl Walker {
    fn walk_selector(&mut self, sel: &A::Selector) {
        match &sel.kind {
            A::SelectorKind::Computed(e) => self.walk_expr(e),
            A::SelectorKind::Qualified(q) => self.walk_qualified(q),
            A::SelectorKind::Descendants(inner) | A::SelectorKind::NullCond(inner) => {
                self.walk_selector_kind(inner);
            }
            A::SelectorKind::Filter(es) => {
                for e in es {
                    self.walk_expr(e);
                }
            }
            A::SelectorKind::ApplyType(_) | A::SelectorKind::Name(_) => {}
        }
    }

    fn walk_selector_kind(&mut self, sel: &A::SelectorKind) {
        match sel {
            A::SelectorKind::Computed(e) => self.walk_expr(e),
            A::SelectorKind::Qualified(q) => self.walk_qualified(q),
            A::SelectorKind::Descendants(next) | A::SelectorKind::NullCond(next) => {
                self.walk_selector_kind(next);
            }
            A::SelectorKind::Filter(es) => {
                for e in es {
                    self.walk_expr(e);
                }
            }
            A::SelectorKind::ApplyType(_) | A::SelectorKind::Name(_) => {}
        }
    }

    fn walk_qualified(&mut self, q: &A::Qualified) {
        if let Some(x) = &q.qualifier {
            self.walk_expr(x);
        }
        if let Some(k) = &q.computed {
            self.walk_expr(k);
        }
    }

    #[expect(
        clippy::match_same_arms,
        reason = "per-kind child iteration; arms differ in destructure only"
    )]
    pub(crate) fn walk_expr(&mut self, e: &A::Expr) {
        match &e.kind {
            A::ExprKind::Ident(name) => self.record(e, name.as_str()),
            A::ExprKind::Null
            | A::ExprKind::Bool(_)
            | A::ExprKind::Number(_)
            | A::ExprKind::Str(_)
            | A::ExprKind::Regex { .. }
            | A::ExprKind::Error(_)
            | A::ExprKind::Undefined
            | A::ExprKind::NaN
            | A::ExprKind::DecimalNaN
            | A::ExprKind::Decimal(_)
            | A::ExprKind::RawText(_)
            | A::ExprKind::Placeholder(_)
            | A::ExprKind::This
            | A::ExprKind::Super => {}
            A::ExprKind::PseudoCall { args, .. } => {
                for a in args {
                    self.walk_expr(a);
                }
            }
            A::ExprKind::Function(f) => self.walk_function(f, true),
            A::ExprKind::Array(items)
            | A::ExprKind::Paren(items)
            | A::ExprKind::Vector { items, .. } => {
                for x in items {
                    self.walk_expr(x);
                }
            }
            A::ExprKind::Object(fields) => {
                for (_, v) in fields {
                    self.walk_expr(v);
                }
            }
            A::ExprKind::Member { base, selector } => {
                self.walk_expr(base);
                self.walk_selector(selector);
            }
            A::ExprKind::Qualified(q) => self.walk_qualified(q),
            A::ExprKind::Call { callee, args } | A::ExprKind::New { callee, args } => {
                self.walk_expr(callee);
                for a in args {
                    self.walk_expr(a);
                }
            }
            A::ExprKind::Assign { target, value, .. } => {
                self.walk_expr(target);
                self.walk_expr(value);
            }
            A::ExprKind::Binary { left, right, .. } => {
                self.walk_expr(left);
                self.walk_expr(right);
            }
            A::ExprKind::Unary { operand, .. } => self.walk_expr(operand),
            A::ExprKind::Delete(operand) => self.walk_expr(operand),
            A::ExprKind::Void(operand) => self.walk_expr(operand),
            A::ExprKind::Iterator(it) => {
                self.walk_expr(&it.object);
                self.walk_expr(&it.index);
            }
            A::ExprKind::Conditional {
                cond,
                then_branch,
                else_branch,
            } => {
                self.walk_expr(cond);
                self.walk_expr(then_branch);
                self.walk_expr(else_branch);
            }
            A::ExprKind::As { value, .. }
            | A::ExprKind::Is { value, .. }
            | A::ExprKind::InstanceOf { value, .. } => self.walk_expr(value),
            A::ExprKind::Box(x)
            | A::ExprKind::ToObject(x)
            | A::ExprKind::Coerce { expr: x, .. } => {
                self.walk_expr(x);
            }
            A::ExprKind::Xml { root, .. } => {
                for x in root.holes() {
                    self.walk_expr(x);
                }
            }
        }
    }
}
