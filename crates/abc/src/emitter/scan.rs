//! Body pre-passes: nesting/`arguments` flags and nested-function collection.

use asc_frontend::ast as A;

/// Scan a body for the activation triggers: any nested function, any
/// `arguments` use outside nested functions, and any `with`/`try` use
/// (the reference sets `NEED_ACTIVATION` exactly when `fexprs > 0`,
/// `isWithUsed`, or `isExceptionsUsed` — `...rest` and `arguments`
/// alone only set `NEED_REST`/`NEED_ARGUMENTS`).
pub(super) fn scan_body_flags(stmts: &[A::Stmt]) -> (bool, bool, bool) {
    let mut scan = FlagScan {
        nested: false,
        arguments: false,
        with_or_try: false,
    };
    for s in stmts {
        scan.stmt(s, 0);
    }
    let needs_activation = scan.nested || scan.with_or_try;
    (scan.nested, scan.arguments, needs_activation)
}

/// Activation-trigger scanner: records nesting and top-level `arguments`
/// uses while walking statements and expressions.
struct FlagScan {
    nested: bool,
    arguments: bool,
    with_or_try: bool,
}

impl FlagScan {
    fn stmt(&mut self, s: &A::Stmt, depth: u32) {
        match s {
            A::Stmt::Function(_) => {
                self.nested = true;
            }
            A::Stmt::Block(ss) => {
                for x in ss {
                    self.stmt(x, depth);
                }
            }
            A::Stmt::Expr(e)
            | A::Stmt::Return(Some(e))
            | A::Stmt::Throw(e)
            | A::Stmt::DefaultXmlNamespace(e) => self.expr(e, depth),
            A::Stmt::Var(v) => {
                self.binding_inits(&v.bindings, depth);
            }
            A::Stmt::If {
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
            A::Stmt::While { cond, body } | A::Stmt::DoWhile { body, cond } => {
                self.expr(cond, depth);
                self.stmt(body, depth);
            }
            A::Stmt::For {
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
            A::Stmt::ForIn {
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
            A::Stmt::Switch { scrutinee, cases } => {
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
            A::Stmt::Try {
                body,
                catches,
                finally,
            } => {
                self.with_or_try = true;
                self.stmt(body, depth);
                for c in catches {
                    self.stmt(&c.body, depth);
                }
                if let Some(f) = finally {
                    self.stmt(f, depth);
                }
            }
            A::Stmt::Labeled { body, .. } => self.stmt(body, depth),
            A::Stmt::With { target, body } => {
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
                self.expr(base, depth + 1);
                self.selector_exprs(selector, depth);
            }
            A::ExprKind::Qualified(q) => {
                if let Some(x) = &q.qualifier {
                    self.expr(x, depth);
                }
                if let Some(k) = &q.computed {
                    self.expr(k, depth);
                }
            }
            A::ExprKind::Call { callee, args } | A::ExprKind::New { callee, args } => {
                self.expr(callee, depth + 1);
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
            A::SelectorKind::Computed(e) => self.expr(e, depth),
            A::SelectorKind::Qualified(q) => {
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
            A::SelectorKind::ApplyType(_) | A::SelectorKind::Name(_) => {}
        }
    }

    fn selector_inner(&mut self, sel: &A::SelectorKind, depth: u32) {
        match sel {
            A::SelectorKind::Computed(e) => self.expr(e, depth),
            A::SelectorKind::Qualified(q) => {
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
            _ => {}
        }
    }
}

/// One function-scoped `var` slot: name, declared type, whether it has an
/// initializer. AS3 `var` is function-scoped (hoisted), so the reference
/// assigns every slot up front and emits defaults for bare bindings at
/// method entry, before any statement (including `constructsuper`).
/// `for`-initializer bindings always take the top default as well (their
/// initializer runs again as an assignment at loop entry).
pub(super) struct HoistedVar {
    pub(super) name: String,
    pub(super) ty: Option<A::TypeExpression>,
    pub(super) has_init: bool,
    pub(super) force_default: bool,
}

/// Collect function-scoped `var` slots in source order (first declaration
/// wins): `var` statements, `for` initializers and `for-in` bindings.
/// Nested function/class/interface bodies belong to their own functions
/// and are excluded.
pub(super) fn collect_hoisted_vars(stmts: &[A::Stmt]) -> Vec<HoistedVar> {
    fn push_bindings(out: &mut Vec<HoistedVar>, bindings: &[A::VarBinding], force_default: bool) {
        for b in bindings {
            if let Some(h) = out.iter_mut().find(|h| h.name == b.name) {
                // A re-declaration of the same slot (`var d = 1; var d = 2;`,
                // or a repeated `for` initializer) forces the entry default
                // too: the reference re-marks the slot as needing init.
                h.force_default = true;
                continue;
            }
            out.push(HoistedVar {
                name: b.name.clone(),
                ty: b.ty.clone(),
                has_init: b.init.is_some(),
                force_default,
            });
        }
    }
    /// `in_flow` tracks definitions inside control flow (loops, `if`,
    /// `try`, `switch`, `with`, labels): the reference flags those slots
    /// for method-entry defaults (`node.block != null`, so the types match
    /// at backwards branches). Bare blocks are transparent (they create no
    /// flow joins); function top level and its bare blocks stay lazy.
    fn walk(out: &mut Vec<HoistedVar>, s: &A::Stmt, in_flow: bool) {
        match s {
            A::Stmt::Block(ss) => {
                for x in ss {
                    walk(out, x, in_flow);
                }
            }
            A::Stmt::Var(v) => push_bindings(out, &v.bindings, in_flow),
            A::Stmt::If {
                then_branch,
                else_branch,
                ..
            } => {
                walk(out, then_branch, true);
                if let Some(e) = else_branch {
                    walk(out, e, true);
                }
            }
            A::Stmt::While { body, .. }
            | A::Stmt::DoWhile { body, .. }
            | A::Stmt::Labeled { body, .. }
            | A::Stmt::With { body, .. } => walk(out, body, true),
            A::Stmt::For { init, body, .. } => {
                if let Some(A::ForInit::Var(v)) = init {
                    push_bindings(out, &v.bindings, in_flow);
                }
                walk(out, body, true);
            }
            A::Stmt::ForIn { binding, body, .. } => {
                if let A::ForInBinding::Var(v) = binding {
                    push_bindings(out, &v.bindings, in_flow);
                }
                walk(out, body, true);
            }
            A::Stmt::Switch { cases, .. } => {
                for c in cases {
                    for x in &c.body {
                        walk(out, x, true);
                    }
                }
            }
            A::Stmt::Try {
                body,
                catches,
                finally,
            } => {
                walk(out, body, true);
                for c in catches {
                    walk(out, &c.body, true);
                }
                if let Some(f) = finally {
                    walk(out, f, true);
                }
            }
            _ => {}
        }
    }
    let mut out: Vec<HoistedVar> = Vec::new();
    for s in stmts {
        walk(&mut out, s, false);
    }
    out
}
