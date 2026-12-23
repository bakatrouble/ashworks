//! Body pre-passes: nesting/`arguments` flags and nested-function collection.

use ash_asc_parser::ast as A;
use ash_asc_parser::visit::Visit;

mod dxns;
mod empty;
mod hoisted;
mod probes;

pub(super) use dxns::last_dxns_before_ctor;
use empty::stmt_is_empty;
pub(super) use hoisted::{HoistedVar, collect_hoisted_vars};

/// Scan a body for the activation triggers: any nested function, any
/// `arguments` use outside nested functions, and any `with`/`try` use
/// (the reference sets `NEED_ACTIVATION` exactly when `fexprs > 0`,
/// `isWithUsed`, or `isExceptionsUsed` — `...rest` and `arguments`
/// alone only set `NEED_REST`/`NEED_ARGUMENTS`).
pub(super) fn scan_body_flags(stmts: &[A::Stmt]) -> (bool, bool, bool, bool) {
    let mut scan = FlagScan {
        nested: false,
        arguments: false,
        with_or_try: false,
        dxns: false,
        depth: 0,
    };
    for s in stmts {
        scan.visit_stmt(s);
    }
    let needs_activation = scan.nested || scan.with_or_try;
    (scan.nested, scan.arguments, needs_activation, scan.dxns)
}

/// Activation-trigger scanner: records nesting and top-level `arguments`
/// uses while walking statements and expressions. Formerly the hand
/// `stmt`/`expr` recursion; now a `Visit`  — the `depth`
/// threaded through the old signatures (incremented only inside filter
/// predicates) is a field.
#[expect(
    clippy::struct_excessive_bools,
    reason = "four independent body-scan trigger flags"
)]
struct FlagScan {
    nested: bool,
    arguments: bool,
    with_or_try: bool,
    dxns: bool,
    depth: u32,
}

impl FlagScan {
    fn selector_exprs(&mut self, sel: &A::Selector) {
        match &sel.kind {
            // A selector named `arguments` (`temp.arguments = …`) is
            // an identifier node to the reference factory and flags
            // the enclosing function (`NodeFactory.java:900-903,915-918`),
            // exactly like a bare `arguments` value.
            A::SelectorKind::Name(name) => {
                if self.depth == 0 && name == "arguments" {
                    self.arguments = true;
                }
            }
            A::SelectorKind::Computed(e) => self.visit_expr(e),
            A::SelectorKind::Qualified(q) => {
                if self.depth == 0 && q.name.as_deref() == Some("arguments") {
                    self.arguments = true;
                }
                if let Some(x) = &q.qualifier {
                    self.visit_expr(x);
                }
                if let Some(k) = &q.computed {
                    self.visit_expr(k);
                }
            }
            A::SelectorKind::Descendants(inner) | A::SelectorKind::NullCond(inner) => {
                self.selector_inner(inner);
            }
            A::SelectorKind::Filter(es) => {
                // The filter loop evaluates predicates under `pushwith`:
                // the reference marks the frame `isWithUsed`.
                self.with_or_try = true;
                self.depth += 1;
                for e in es {
                    self.visit_expr(e);
                }
                self.depth -= 1;
            }
            A::SelectorKind::ApplyType(_) => {}
        }
    }

    fn selector_inner(&mut self, sel: &A::SelectorKind) {
        match sel {
            A::SelectorKind::Name(name) => {
                if self.depth == 0 && name == "arguments" {
                    self.arguments = true;
                }
            }
            A::SelectorKind::Computed(e) => self.visit_expr(e),
            A::SelectorKind::Qualified(q) => {
                if self.depth == 0 && q.name.as_deref() == Some("arguments") {
                    self.arguments = true;
                }
                if let Some(x) = &q.qualifier {
                    self.visit_expr(x);
                }
                if let Some(k) = &q.computed {
                    self.visit_expr(k);
                }
            }
            A::SelectorKind::Descendants(next) | A::SelectorKind::NullCond(next) => {
                self.selector_inner(next);
            }
            A::SelectorKind::Filter(es) => {
                self.with_or_try = true;
                self.depth += 1;
                for e in es {
                    self.visit_expr(e);
                }
                self.depth -= 1;
            }
            A::SelectorKind::ApplyType(_) => {}
        }
    }
}

impl<'ast> Visit<'ast> for FlagScan {
    #[expect(
        clippy::too_many_lines,
        clippy::cognitive_complexity,
        reason = "statement walker mirrors the AST container shapes"
    )]
    fn visit_stmt(&mut self, s: &'ast A::Stmt) {
        match &s.kind {
            A::StmtKind::Function(_) => {
                self.nested = true;
            }
            A::StmtKind::Block(ss) => {
                for x in ss {
                    self.visit_stmt(x);
                }
            }
            A::StmtKind::DefaultXmlNamespace(e) => {
                self.dxns = true;
                self.visit_expr(e);
            }
            A::StmtKind::Expr(e)
            | A::StmtKind::Return { expr: Some(e), .. }
            | A::StmtKind::Throw(e) => {
                self.visit_expr(e);
            }
            A::StmtKind::Var(v) => {
                for b in &v.bindings {
                    if let Some(e) = &b.init {
                        self.visit_expr(e);
                    }
                }
            }
            A::StmtKind::If {
                cond,
                then_branch,
                else_branch,
            } => {
                self.visit_expr(cond);
                self.visit_stmt(then_branch);
                if let Some(e) = else_branch {
                    self.visit_stmt(e);
                }
            }
            A::StmtKind::While { cond, body } | A::StmtKind::DoWhile { body, cond } => {
                self.visit_expr(cond);
                self.visit_stmt(body);
            }
            A::StmtKind::For {
                init,
                cond,
                step,
                body,
            } => {
                match init {
                    Some(A::ForInit::Var(v)) => {
                        for b in &v.bindings {
                            if let Some(e) = &b.init {
                                self.visit_expr(e);
                            }
                        }
                    }
                    Some(A::ForInit::Expr(e)) => self.visit_expr(e),
                    None => {}
                }
                if let Some(c) = cond {
                    self.visit_expr(c);
                }
                if let Some(s) = step {
                    self.visit_expr(s);
                }
                self.visit_stmt(body);
            }
            A::StmtKind::ForIn {
                binding,
                target,
                body,
                ..
            } => {
                match binding {
                    A::ForInBinding::Var(v) => {
                        for b in &v.bindings {
                            if let Some(e) = &b.init {
                                self.visit_expr(e);
                            }
                        }
                    }
                    A::ForInBinding::Expr(e) => self.visit_expr(e),
                }
                self.visit_expr(target);
                self.visit_stmt(body);
            }
            A::StmtKind::Switch { scrutinee, cases } => {
                self.visit_expr(scrutinee);
                for c in cases {
                    if let Some(v) = &c.value {
                        self.visit_expr(v);
                    }
                    for x in &c.body {
                        self.visit_stmt(x);
                    }
                }
            }
            A::StmtKind::Try {
                body,
                catches,
                finally,
            } => {
                // The reference activates for `try` only when handlers
                // do work: a `finally` (even empty) or any catch whose
                // body holds a statement (an `Empty` counts; nested
                // empty blocks do not). Empty-catch-only tries stay in
                // register mode (probe-verified).
                if finally.is_some() || catches.iter().any(|c| !stmt_is_empty(&c.body)) {
                    self.with_or_try = true;
                }
                self.visit_stmt(body);
                for c in catches {
                    self.visit_stmt(&c.body);
                }
                if let Some(f) = finally {
                    self.visit_stmt(f);
                }
            }
            A::StmtKind::Labeled { body, .. } => self.visit_stmt(body),
            A::StmtKind::With { target, body } => {
                self.with_or_try = true;
                self.visit_expr(target);
                self.visit_stmt(body);
            }
            A::StmtKind::Empty
            | A::StmtKind::Include(_)
            | A::StmtKind::UsePragma(_)
            | A::StmtKind::BinaryDef(_)
            | A::StmtKind::Interface(_)
            | A::StmtKind::Import(_)
            | A::StmtKind::UseNamespace { .. }
            | A::StmtKind::Break { .. }
            | A::StmtKind::Continue { .. }
            | A::StmtKind::Class(_)
            | A::StmtKind::SuperCall { .. }
            | A::StmtKind::NamespaceDef { .. }
            | A::StmtKind::Return { expr: None, .. }
            | A::StmtKind::RawText(_)
            | A::StmtKind::Placeholder(_)
            | A::StmtKind::Comment(_)
            | A::StmtKind::Error(_) => {}
        }
    }

    fn visit_expr(&mut self, e: &'ast A::Expr) {
        match &e.kind {
            A::ExprKind::Ident(name) => {
                if self.depth == 0 && name == "arguments" {
                    self.arguments = true;
                }
            }
            A::ExprKind::Function(_) => {
                self.nested = true;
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
                self.selector_exprs(selector);
            }
            A::ExprKind::Qualified(q) => {
                // `ns::arguments`: the qualified-identifier factory
                // flags `arguments` by name (`NodeFactory.java:1816-1819`).
                if self.depth == 0 && q.name.as_deref() == Some("arguments") {
                    self.arguments = true;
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
            | A::ExprKind::Iterator(_) => {}
        }
    }
}
