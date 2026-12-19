//! Body pre-passes: nesting/`arguments` flags and nested-function collection.

use asc_parser::ast as A;

mod dxns;
mod hoisted;

pub(super) use dxns::last_dxns_before_ctor;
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
    };
    for s in stmts {
        scan.stmt(s, 0);
    }
    let needs_activation = scan.nested || scan.with_or_try;
    (scan.nested, scan.arguments, needs_activation, scan.dxns)
}

/// Activation-trigger scanner: records nesting and top-level `arguments`
/// uses while walking statements and expressions.
#[allow(
    clippy::struct_excessive_bools,
    reason = "four independent body-scan trigger flags"
)]
struct FlagScan {
    nested: bool,
    arguments: bool,
    with_or_try: bool,
    dxns: bool,
}

impl FlagScan {
    #[allow(
        clippy::too_many_lines,
        reason = "statement walker mirrors the AST container shapes"
    )]
    fn stmt(&mut self, s: &A::Stmt, depth: u32) {
        match &s.kind {
            A::StmtKind::Function(_) => {
                self.nested = true;
            }
            A::StmtKind::Block(ss) => {
                for x in ss {
                    self.stmt(x, depth);
                }
            }
            A::StmtKind::DefaultXmlNamespace(e) => {
                self.dxns = true;
                self.expr(e, depth);
            }
            A::StmtKind::Expr(e)
            | A::StmtKind::Return { expr: Some(e), .. }
            | A::StmtKind::Throw(e) => {
                self.expr(e, depth);
            }
            A::StmtKind::Var(v) => {
                self.binding_inits(&v.bindings, depth);
            }
            A::StmtKind::If {
                cond,
                then_branch,
                else_branch,
            } => {
                self.expr(cond, depth);
                self.stmt(then_branch, depth);
                if let Some(e) = else_branch {
                    self.stmt(e, depth);
                }
            }
            A::StmtKind::While { cond, body } | A::StmtKind::DoWhile { body, cond } => {
                self.expr(cond, depth);
                self.stmt(body, depth);
            }
            A::StmtKind::For {
                init,
                cond,
                step,
                body,
            } => {
                match init {
                    Some(A::ForInit::Var(v)) => {
                        self.binding_inits(&v.bindings, depth);
                    }
                    Some(A::ForInit::Expr(e)) => self.expr(e, depth),
                    None => {}
                }
                if let Some(c) = cond {
                    self.expr(c, depth);
                }
                if let Some(s) = step {
                    self.expr(s, depth);
                }
                self.stmt(body, depth);
            }
            A::StmtKind::ForIn {
                binding,
                target,
                body,
                ..
            } => {
                match binding {
                    A::ForInBinding::Var(v) => {
                        self.binding_inits(&v.bindings, depth);
                    }
                    A::ForInBinding::Expr(e) => self.expr(e, depth),
                }
                self.expr(target, depth);
                self.stmt(body, depth);
            }
            A::StmtKind::Switch { scrutinee, cases } => {
                self.expr(scrutinee, depth);
                for c in cases {
                    if let Some(v) = &c.value {
                        self.expr(v, depth);
                    }
                    for x in &c.body {
                        self.stmt(x, depth);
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
                self.stmt(body, depth);
                for c in catches {
                    self.stmt(&c.body, depth);
                }
                if let Some(f) = finally {
                    self.stmt(f, depth);
                }
            }
            A::StmtKind::Labeled { body, .. } => self.stmt(body, depth),
            A::StmtKind::With { target, body } => {
                self.with_or_try = true;
                self.expr(target, depth);
                self.stmt(body, depth);
            }
            _ => {}
        }
    }

    /// Scan `var` binding initializers for activation triggers.
    fn binding_inits(&mut self, bindings: &[A::VarBinding], depth: u32) {
        for b in bindings {
            if let Some(e) = &b.init {
                self.expr(e, depth);
            }
        }
    }

    fn expr(&mut self, e: &A::Expr, depth: u32) {
        match &e.kind {
            A::ExprKind::Ident(name) => {
                if depth == 0 && name == "arguments" {
                    self.arguments = true;
                }
            }
            A::ExprKind::Function(f) => {
                self.nested = true;
                let _ = f;
            }
            A::ExprKind::Array(items)
            | A::ExprKind::Paren(items)
            | A::ExprKind::Vector { items, .. } => {
                for x in items {
                    self.expr(x, depth);
                }
            }
            A::ExprKind::Object(fields) => {
                for (_, v) in fields {
                    self.expr(v, depth);
                }
            }
            A::ExprKind::Member { base, selector } => {
                self.expr(base, depth);
                self.selector_exprs(selector, depth);
            }
            A::ExprKind::Qualified(q) => {
                // `ns::arguments`: the qualified-identifier factory
                // flags `arguments` by name (`NodeFactory.java:1816-1819`).
                if depth == 0 && q.name.as_deref() == Some("arguments") {
                    self.arguments = true;
                }
                if let Some(x) = &q.qualifier {
                    self.expr(x, depth);
                }
                if let Some(k) = &q.computed {
                    self.expr(k, depth);
                }
            }
            A::ExprKind::Call { callee, args } | A::ExprKind::New { callee, args } => {
                self.expr(callee, depth);
                for a in args {
                    self.expr(a, depth);
                }
            }
            A::ExprKind::Assign { target, value, .. } => {
                self.expr(target, depth);
                self.expr(value, depth);
            }
            A::ExprKind::Binary { left, right, .. } => {
                self.expr(left, depth);
                self.expr(right, depth);
            }
            A::ExprKind::Unary { operand, .. }
            | A::ExprKind::Delete(operand)
            | A::ExprKind::Void(operand) => self.expr(operand, depth),
            A::ExprKind::Conditional {
                cond,
                then_branch,
                else_branch,
            } => {
                self.expr(cond, depth);
                self.expr(then_branch, depth);
                self.expr(else_branch, depth);
            }
            A::ExprKind::As { value, .. }
            | A::ExprKind::Is { value, .. }
            | A::ExprKind::InstanceOf { value, .. } => self.expr(value, depth),
            A::ExprKind::Box(x)
            | A::ExprKind::ToObject(x)
            | A::ExprKind::Coerce { expr: x, .. } => self.expr(x, depth),
            A::ExprKind::Xml { parts, .. } => {
                for p in parts {
                    if let A::XmlPart::Expr(x) = p {
                        self.expr(x, depth);
                    }
                }
            }
            _ => {}
        }
    }

    fn selector_exprs(&mut self, sel: &A::Selector, depth: u32) {
        match &sel.kind {
            // A selector named `arguments` (`temp.arguments = …`) is
            // an identifier node to the reference factory and flags
            // the enclosing function (`NodeFactory.java:900-903,915-918`),
            // exactly like a bare `arguments` value.
            A::SelectorKind::Name(name) => {
                if depth == 0 && name == "arguments" {
                    self.arguments = true;
                }
            }
            A::SelectorKind::Computed(e) => self.expr(e, depth),
            A::SelectorKind::Qualified(q) => {
                if depth == 0 && q.name.as_deref() == Some("arguments") {
                    self.arguments = true;
                }
                if let Some(x) = &q.qualifier {
                    self.expr(x, depth);
                }
                if let Some(k) = &q.computed {
                    self.expr(k, depth);
                }
            }
            A::SelectorKind::Descendants(inner) => self.selector_inner(inner, depth),
            A::SelectorKind::Filter(es) => {
                // The filter loop evaluates predicates under `pushwith`:
                // the reference marks the frame `isWithUsed`.
                self.with_or_try = true;
                for e in es {
                    self.expr(e, depth + 1);
                }
            }
            A::SelectorKind::ApplyType(_) => {}
        }
    }

    fn selector_inner(&mut self, sel: &A::SelectorKind, depth: u32) {
        match sel {
            A::SelectorKind::Name(name) => {
                if depth == 0 && name == "arguments" {
                    self.arguments = true;
                }
            }
            A::SelectorKind::Computed(e) => self.expr(e, depth),
            A::SelectorKind::Qualified(q) => {
                if depth == 0 && q.name.as_deref() == Some("arguments") {
                    self.arguments = true;
                }
                if let Some(x) = &q.qualifier {
                    self.expr(x, depth);
                }
                if let Some(k) = &q.computed {
                    self.expr(k, depth);
                }
            }
            A::SelectorKind::Descendants(next) => self.selector_inner(next, depth),
            A::SelectorKind::Filter(es) => {
                self.with_or_try = true;
                for e in es {
                    self.expr(e, depth + 1);
                }
            }
            A::SelectorKind::ApplyType(_) => {}
        }
    }
}

/// Whether a statement carries no handler work for the try-activation
/// trigger: only (nested) empty blocks qualify. An `Empty` statement
/// (`;`, or a stripped bare `trace(...)`) still counts as a statement
/// in the reference and activates — probe-verified (`catch {}` and
/// `catch { {} }` stay register-mode; `catch { ; }` activates).
fn stmt_is_empty(s: &A::Stmt) -> bool {
    match &s.kind {
        A::StmtKind::Block(ss) => ss.iter().all(stmt_is_empty),
        _ => false,
    }
}
