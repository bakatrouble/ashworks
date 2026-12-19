//! Expression probes for the filter-touch scan (split from `filter.rs`
//! for the line cap; FLEX-291 S1).

use asc_parser::ast as A;
use asc_parser::visit::Visit;
use std::collections::HashSet;

/// Whether `e` contains an E4X filter selector (member-chain bases and
/// computed selector expressions descended; nested function bodies
/// excluded). Probe form of the former hand `contains_filter`.
#[derive(Default)]
pub(super) struct FilterProbe {
    found: bool,
}

impl FilterProbe {
    fn selector_has_filter(&mut self, k: &A::SelectorKind) {
        match k {
            A::SelectorKind::Filter(_) => self.found = true,
            A::SelectorKind::Descendants(inner) => self.selector_has_filter(inner),
            A::SelectorKind::Computed(e) => self.visit_expr(e),
            A::SelectorKind::Name(_)
            | A::SelectorKind::Qualified(_)
            | A::SelectorKind::ApplyType(_) => {}
        }
    }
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
                }
                self.visit_expr(base);
                if !self.found {
                    self.selector_has_filter(&selector.kind);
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

pub(super) fn contains_filter(e: &A::Expr) -> bool {
    let mut probe = FilterProbe::default();
    probe.visit_expr(e);
    probe.found
}

/// Whether `e` contains a function literal (nested bodies excluded
/// beyond the literal itself). Probe form of `expr_has_function`.
#[derive(Default)]
pub(super) struct FunctionProbe {
    found: bool,
}

impl<'ast> Visit<'ast> for FunctionProbe {
    fn visit_expr(&mut self, e: &'ast A::Expr) {
        if self.found {
            return;
        }
        match &e.kind {
            A::ExprKind::Function(_) => self.found = true,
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
            A::ExprKind::Binary { left, right, .. } => {
                self.visit_expr(left);
                self.visit_expr(right);
            }
            A::ExprKind::Unary { operand, .. } => self.visit_expr(operand),
            A::ExprKind::Conditional {
                cond,
                then_branch,
                else_branch,
            } => {
                self.visit_expr(cond);
                self.visit_expr(then_branch);
                self.visit_expr(else_branch);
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
                    A::SelectorKind::Name(_)
                    | A::SelectorKind::Qualified(_)
                    | A::SelectorKind::Descendants(_)
                    | A::SelectorKind::ApplyType(_) => {}
                }
            }
            A::ExprKind::Null
            | A::ExprKind::Bool(_)
            | A::ExprKind::Number(_)
            | A::ExprKind::Str(_)
            | A::ExprKind::Regex { .. }
            | A::ExprKind::Error(_)
            | A::ExprKind::This
            | A::ExprKind::Super
            | A::ExprKind::Ident(_)
            | A::ExprKind::Qualified(_)
            | A::ExprKind::Vector { .. }
            | A::ExprKind::Iterator(_)
            | A::ExprKind::Assign { .. }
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

pub(super) fn expr_has_function(e: &A::Expr) -> bool {
    let mut probe = FunctionProbe::default();
    probe.visit_expr(e);
    probe.found
}

/// Whether the statement is an empty (nested) block — the shape
/// that does not count as catch work for activation (mirrors the
/// emitter's try-activation trigger).
pub(super) fn stmt_is_empty(s: &A::Stmt) -> bool {
    #[derive(Default)]
    struct EmptyProbe {
        empty: bool,
    }
    impl<'ast> Visit<'ast> for EmptyProbe {
        fn visit_stmt(&mut self, s: &'ast A::Stmt) {
            match &s.kind {
                A::StmtKind::Block(ss) => {
                    for x in ss {
                        self.visit_stmt(x);
                    }
                }
                A::StmtKind::Empty
                | A::StmtKind::Expr(_)
                | A::StmtKind::Var(_)
                | A::StmtKind::Function(_)
                | A::StmtKind::Class(_)
                | A::StmtKind::Interface(_)
                | A::StmtKind::Import(_)
                | A::StmtKind::Include(_)
                | A::StmtKind::UseNamespace { .. }
                | A::StmtKind::Break { .. }
                | A::StmtKind::Continue { .. }
                | A::StmtKind::If { .. }
                | A::StmtKind::While { .. }
                | A::StmtKind::DoWhile { .. }
                | A::StmtKind::For { .. }
                | A::StmtKind::ForIn { .. }
                | A::StmtKind::Switch { .. }
                | A::StmtKind::Try { .. }
                | A::StmtKind::Return { .. }
                | A::StmtKind::Throw(_)
                | A::StmtKind::Labeled { .. }
                | A::StmtKind::SuperCall { .. }
                | A::StmtKind::With { .. }
                | A::StmtKind::DefaultXmlNamespace(_)
                | A::StmtKind::NamespaceDef { .. }
                | A::StmtKind::UsePragma(_)
                | A::StmtKind::BinaryDef(_)
                | A::StmtKind::Error(_) => {
                    self.empty = false;
                }
            }
        }
    }
    let mut probe = EmptyProbe { empty: true };
    probe.visit_stmt(s);
    probe.empty
}

/// `(has_filter, has_ternary)` probe for an expression, nested
/// function bodies excluded (former hand `expr_flags`, FLEX-291 S1).
#[derive(Default)]
pub(super) struct FlagsProbe {
    has_filter: bool,
    has_ternary: bool,
}

impl FlagsProbe {
    fn sel_filter(&mut self, k: &A::SelectorKind) {
        match k {
            A::SelectorKind::Filter(_) => self.has_filter = true,
            A::SelectorKind::Descendants(inner) => self.sel_filter(inner),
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
            A::ExprKind::Xml { parts, .. } => {
                for p in parts {
                    if let A::XmlPart::Expr(x) = p {
                        self.visit_expr(x);
                    }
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
