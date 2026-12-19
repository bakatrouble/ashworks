//! `default xml namespace` propagation scan: the last directive in
//! class members declared before the constructor (source order).

use asc_parser::ast as A;

/// Last `default xml namespace` directive in class members declared
/// before the constructor (source order), descending into nested
/// function bodies, blocks and `try` scopes (the reference carries
/// the accumulated dxns state into the explicit ctor). Nested
/// classes/interfaces are separate scopes and are not descended.
pub(in crate::emitter) fn last_dxns_before_ctor(
    members: &[A::Stmt],
    class: &str,
) -> Option<(A::Expr, A::FunctionDef)> {
    let mut scan = DxnsScan {
        last: None,
        fn_stack: Vec::new(),
    };
    for m in members {
        if is_ctor_def(m, class) {
            break;
        }
        scan.stmt(m);
    }
    scan.last
}

fn is_ctor_def(m: &A::Stmt, class: &str) -> bool {
    matches!(&m.kind, A::StmtKind::Function(f)
        if !f.attrs.iter().any(|a| a == "static")
            && !f.is_getter
            && !f.is_setter
            && f.name.as_deref() == Some(class))
}

struct DxnsScan {
    last: Option<(A::Expr, A::FunctionDef)>,
    fn_stack: Vec<A::FunctionDef>,
}

impl DxnsScan {
    fn in_fn(&mut self, f: &A::FunctionDef, walk: impl FnOnce(&mut Self)) {
        self.fn_stack.push(f.clone());
        walk(self);
        self.fn_stack.pop();
    }

    fn body(&mut self, body: &[A::Stmt]) {
        for s in body {
            self.stmt(s);
        }
    }

    #[allow(
        clippy::too_many_lines,
        clippy::cognitive_complexity,
        reason = "statement walker mirrors FlagScan container traversal"
    )]
    fn stmt(&mut self, s: &A::Stmt) {
        match &s.kind {
            A::StmtKind::DefaultXmlNamespace(e) => {
                if let Some(origin) = self.fn_stack.last() {
                    self.last = Some((e.clone(), origin.clone()));
                }
                self.expr(e);
            }
            A::StmtKind::Function(f) => {
                self.in_fn(f, |scan| {
                    if let Some(b) = &f.body {
                        scan.body(b);
                    }
                });
            }
            A::StmtKind::Block(ss) => self.body(ss),
            A::StmtKind::Expr(e)
            | A::StmtKind::Return { expr: Some(e), .. }
            | A::StmtKind::Throw(e) => {
                self.expr(e);
            }
            A::StmtKind::Var(v) => {
                for b in &v.bindings {
                    if let Some(e) = &b.init {
                        self.expr(e);
                    }
                }
            }
            A::StmtKind::If {
                cond,
                then_branch,
                else_branch,
            } => {
                self.expr(cond);
                self.stmt(then_branch);
                if let Some(e) = else_branch {
                    self.stmt(e);
                }
            }
            A::StmtKind::While { cond, body } | A::StmtKind::DoWhile { body, cond } => {
                self.expr(cond);
                self.stmt(body);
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
                                self.expr(e);
                            }
                        }
                    }
                    Some(A::ForInit::Expr(e)) => self.expr(e),
                    None => {}
                }
                if let Some(c) = cond {
                    self.expr(c);
                }
                if let Some(s) = step {
                    self.expr(s);
                }
                self.stmt(body);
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
                                self.expr(e);
                            }
                        }
                    }
                    A::ForInBinding::Expr(e) => self.expr(e),
                }
                self.expr(target);
                self.stmt(body);
            }
            A::StmtKind::Switch { scrutinee, cases } => {
                self.expr(scrutinee);
                for c in cases {
                    if let Some(v) = &c.value {
                        self.expr(v);
                    }
                    self.body(&c.body);
                }
            }
            A::StmtKind::Try {
                body,
                catches,
                finally,
            } => {
                self.stmt(body);
                for c in catches {
                    self.stmt(&c.body);
                }
                if let Some(f) = finally {
                    self.stmt(f);
                }
            }
            A::StmtKind::Labeled { body, .. } => self.stmt(body),
            A::StmtKind::With { target, body } => {
                self.expr(target);
                self.stmt(body);
            }
            _ => {}
        }
    }

    fn expr(&mut self, e: &A::Expr) {
        match &e.kind {
            A::ExprKind::Function(f) => {
                self.in_fn(f, |scan| {
                    if let Some(b) = &f.body {
                        scan.body(b);
                    }
                });
            }
            A::ExprKind::Array(items)
            | A::ExprKind::Paren(items)
            | A::ExprKind::Vector { items, .. } => {
                for x in items {
                    self.expr(x);
                }
            }
            A::ExprKind::Object(fields) => {
                for (_, v) in fields {
                    self.expr(v);
                }
            }
            A::ExprKind::Member { base, selector } => {
                self.expr(base);
                self.selector(selector);
            }
            A::ExprKind::Qualified(q) => {
                if let Some(x) = &q.qualifier {
                    self.expr(x);
                }
                if let Some(k) = &q.computed {
                    self.expr(k);
                }
            }
            A::ExprKind::Call { callee, args } | A::ExprKind::New { callee, args } => {
                self.expr(callee);
                for a in args {
                    self.expr(a);
                }
            }
            A::ExprKind::Assign { target, value, .. } => {
                self.expr(target);
                self.expr(value);
            }
            A::ExprKind::Binary { left, right, .. } => {
                self.expr(left);
                self.expr(right);
            }
            A::ExprKind::Unary { operand, .. }
            | A::ExprKind::Delete(operand)
            | A::ExprKind::Void(operand) => self.expr(operand),
            A::ExprKind::Conditional {
                cond,
                then_branch,
                else_branch,
            } => {
                self.expr(cond);
                self.expr(then_branch);
                self.expr(else_branch);
            }
            A::ExprKind::As { value, .. }
            | A::ExprKind::Is { value, .. }
            | A::ExprKind::InstanceOf { value, .. } => self.expr(value),
            A::ExprKind::Box(x)
            | A::ExprKind::ToObject(x)
            | A::ExprKind::Coerce { expr: x, .. } => {
                self.expr(x);
            }
            A::ExprKind::Xml { parts, .. } => {
                for p in parts {
                    if let A::XmlPart::Expr(x) = p {
                        self.expr(x);
                    }
                }
            }
            _ => {}
        }
    }

    fn selector(&mut self, sel: &A::Selector) {
        self.selector_kind(&sel.kind);
    }

    fn selector_kind(&mut self, kind: &A::SelectorKind) {
        match kind {
            A::SelectorKind::Computed(e) => self.expr(e),
            A::SelectorKind::Descendants(inner) => self.selector_kind(inner),
            A::SelectorKind::Qualified(q) => {
                if let Some(x) = &q.qualifier {
                    self.expr(x);
                }
                if let Some(k) = &q.computed {
                    self.expr(k);
                }
            }
            A::SelectorKind::Filter(es) => {
                for x in es {
                    self.expr(x);
                }
            }
            _ => {}
        }
    }
}
