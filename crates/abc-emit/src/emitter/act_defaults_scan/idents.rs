//! Declared-identifier collectors for the filter-touch scan (split
//! from `filter.rs` for the line cap;).

use ash_asc_parser::Symbol;
use ash_asc_parser::ast as A;
use ash_asc_parser::visit::Visit;
use std::collections::HashSet;

/// All declared identifiers referenced in `e` (nested function bodies
/// excluded): filter bases, predicate names and results. Collector
/// form of the former hand `collect_idents` (its deliberately narrow
/// arm set is preserved: assignments, conditionals, casts and object
/// spreads beyond field values are not descended).
pub(super) struct IdentCollector<'a> {
    pub(super) declared: &'a HashSet<Symbol>,
    pub(super) out: &'a mut HashSet<Symbol>,
}

impl<'ast> Visit<'ast> for IdentCollector<'_> {
    fn visit_expr(&mut self, e: &'ast A::Expr) {
        match &e.kind {
            A::ExprKind::Ident(n) => {
                if self.declared.contains(n) {
                    self.out.insert(*n);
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
            A::ExprKind::Member { base, selector } => {
                self.visit_expr(base);
                match &selector.kind {
                    A::SelectorKind::Computed(x) => self.visit_expr(x),
                    A::SelectorKind::Filter(es) => {
                        for x in es {
                            self.visit_expr(x);
                        }
                    }
                    A::SelectorKind::Descendants(inner) | A::SelectorKind::NullCond(inner) => {
                        if let A::SelectorKind::Filter(es) = &**inner {
                            for x in es {
                                self.visit_expr(x);
                            }
                        }
                    }
                    A::SelectorKind::Name(_)
                    | A::SelectorKind::Qualified(_)
                    | A::SelectorKind::ApplyType(_) => {}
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
            A::ExprKind::Binary { left, right, .. } => {
                self.visit_expr(left);
                self.visit_expr(right);
            }
            A::ExprKind::Unary { operand, .. } => self.visit_expr(operand),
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
            | A::ExprKind::Qualified(_)
            | A::ExprKind::Vector { .. }
            | A::ExprKind::Iterator(_)
            | A::ExprKind::Assign { .. }
            | A::ExprKind::Conditional { .. }
            | A::ExprKind::As { .. }
            | A::ExprKind::Is { .. }
            | A::ExprKind::InstanceOf { .. }
            | A::ExprKind::Box(_)
            | A::ExprKind::ToObject(_)
            | A::ExprKind::Coerce { .. }
            | A::ExprKind::Delete(_)
            | A::ExprKind::Void(_)
            | A::ExprKind::Xml { .. } => {}
        }
    }
}

/// Whether any filter predicate in `e` references a declared local
/// (the shape that defaults the filter's result variable). Probe
/// form of the former hand `predicate_refs_declared`; `is` casts are
/// not descended, mirroring the hand arm set.
pub(super) struct PredicateProbe<'a> {
    declared: &'a HashSet<Symbol>,
    found: bool,
}

impl PredicateProbe<'_> {
    fn in_filter_preds(&mut self, k: &A::SelectorKind) {
        match k {
            A::SelectorKind::Filter(es) => {
                let mut found = HashSet::new();
                let mut collector = IdentCollector {
                    declared: self.declared,
                    out: &mut found,
                };
                for x in es {
                    collector.visit_expr(x);
                }
                if !found.is_empty() {
                    self.found = true;
                }
            }
            A::SelectorKind::Descendants(inner) | A::SelectorKind::NullCond(inner) => {
                self.in_filter_preds(inner);
            }
            A::SelectorKind::Name(_)
            | A::SelectorKind::Computed(_)
            | A::SelectorKind::Qualified(_)
            | A::SelectorKind::ApplyType(_) => {}
        }
    }
}

impl<'ast> Visit<'ast> for PredicateProbe<'_> {
    fn visit_expr(&mut self, e: &'ast A::Expr) {
        if self.found {
            return;
        }
        match &e.kind {
            A::ExprKind::Member { base, selector } => {
                self.in_filter_preds(&selector.kind);
                if !self.found {
                    self.visit_expr(base);
                }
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
            A::ExprKind::Conditional {
                cond,
                then_branch,
                else_branch,
            } => {
                self.visit_expr(cond);
                self.visit_expr(then_branch);
                self.visit_expr(else_branch);
            }
            A::ExprKind::As { value, .. } | A::ExprKind::InstanceOf { value, .. } => {
                self.visit_expr(value);
            }
            A::ExprKind::Box(x)
            | A::ExprKind::ToObject(x)
            | A::ExprKind::Coerce { expr: x, .. } => self.visit_expr(x),
            A::ExprKind::Xml { root, .. } => {
                for x in root.holes() {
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
            | A::ExprKind::Qualified(_)
            | A::ExprKind::Is { .. }
            | A::ExprKind::Iterator(_) => {}
        }
    }
}

pub(super) fn predicate_refs_declared(e: &A::Expr, declared: &HashSet<Symbol>) -> bool {
    let mut probe = PredicateProbe {
        declared,
        found: false,
    };
    probe.visit_expr(e);
    probe.found
}
