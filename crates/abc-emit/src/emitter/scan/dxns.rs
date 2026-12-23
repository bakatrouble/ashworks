//! `default xml namespace` propagation scan: the last directive in
//! class members declared before the constructor (source order).

use ash_asc_parser::ast as A;
use ash_asc_parser::visit::Visit;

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
        scan.visit_stmt(m);
    }
    scan.last
}

fn is_ctor_def(m: &A::Stmt, class: &str) -> bool {
    matches!(&m.kind, A::StmtKind::Function(f)
        if !f.attrs.has_modifier(A::Modifiers::STATIC)
            && !f.is_getter
            && !f.is_setter
            && f.name.as_deref() == Some(class))
}

/// `Visit` form of the former hand `stmt`/`expr` recursion
/// ; `fn_stack` clones keep the origin function defs.
struct DxnsScan {
    last: Option<(A::Expr, A::FunctionDef)>,
    fn_stack: Vec<A::FunctionDef>,
}

impl DxnsScan {
    fn selector_kind(&mut self, kind: &A::SelectorKind) {
        match kind {
            A::SelectorKind::Computed(e) => self.visit_expr(e),
            A::SelectorKind::Descendants(inner) | A::SelectorKind::NullCond(inner) => {
                self.selector_kind(inner);
            }
            A::SelectorKind::Qualified(q) => {
                if let Some(x) = &q.qualifier {
                    self.visit_expr(x);
                }
                if let Some(k) = &q.computed {
                    self.visit_expr(k);
                }
            }
            A::SelectorKind::Filter(es) => {
                for x in es {
                    self.visit_expr(x);
                }
            }
            A::SelectorKind::Name(_) | A::SelectorKind::ApplyType(_) => {}
        }
    }
}

impl<'ast> Visit<'ast> for DxnsScan {
    fn visit_function_def(&mut self, f: &'ast A::FunctionDef) {
        self.fn_stack.push(f.clone());
        if let Some(b) = &f.body {
            for s in b {
                self.visit_stmt(s);
            }
        }
        self.fn_stack.pop();
    }

    #[expect(
        clippy::too_many_lines,
        clippy::cognitive_complexity,
        reason = "statement walker mirrors FlagScan container traversal"
    )]
    fn visit_stmt(&mut self, s: &'ast A::Stmt) {
        match &s.kind {
            A::StmtKind::DefaultXmlNamespace(e) => {
                if let Some(origin) = self.fn_stack.last() {
                    self.last = Some((e.clone(), origin.clone()));
                }
                self.visit_expr(e);
            }
            A::StmtKind::Function(f) => self.visit_function_def(f),
            A::StmtKind::Block(ss) => {
                for x in ss {
                    self.visit_stmt(x);
                }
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
            A::ExprKind::Function(f) => self.visit_function_def(f),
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
                self.selector_kind(&selector.kind);
            }
            A::ExprKind::Qualified(q) => {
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
            | A::ExprKind::Ident(_)
            | A::ExprKind::Iterator(_) => {}
        }
    }
}
