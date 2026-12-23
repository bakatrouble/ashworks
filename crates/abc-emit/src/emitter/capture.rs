//! Captured-variable name analysis for nested closures.

use ash_asc_parser::Symbol;
use ash_asc_parser::ast as A;
use ash_asc_parser::visit::Visit;
use std::collections::HashSet;

/// Names declared in this function that a nested function references
/// (directly or through intermediate closures), unless an intermediate
/// function declares the name itself. Such slots need entry defaults.
pub(super) fn captured_var_names(body: &[A::Stmt], declared: &HashSet<Symbol>) -> HashSet<Symbol> {
    let mut out = HashSet::new();
    let mut scan = CaptureScan {
        declared,
        shadow_stack: Vec::new(),
        out: &mut out,
    };
    for s in body {
        scan.visit_stmt(s);
    }
    out
}

/// Shadow-set marker: present once the walk is inside a nested
/// function (outer-body references are not captures).
const CAP_INSIDE: &str = "\0cap-inside";

/// `Visit` form of the former hand `cap_stmts`/`cap_expr` recursion
///: the shadow set threaded through the old signatures
/// is a stack (cloned+extended per nested function, popped on exit).
struct CaptureScan<'a> {
    declared: &'a HashSet<Symbol>,
    shadow_stack: Vec<HashSet<Symbol>>,
    out: &'a mut HashSet<Symbol>,
}

impl CaptureScan<'_> {
    fn shadow(&self) -> Option<&HashSet<Symbol>> {
        self.shadow_stack.last()
    }

    fn cap_selector(&mut self, sel: &A::Selector) {
        match &sel.kind {
            A::SelectorKind::Computed(e) => self.visit_expr(e),
            A::SelectorKind::Qualified(q) => {
                if let Some(x) = &q.qualifier {
                    self.visit_expr(x);
                }
                if let Some(k) = &q.computed {
                    self.visit_expr(k);
                }
            }
            A::SelectorKind::Descendants(inner) | A::SelectorKind::NullCond(inner) => {
                match &**inner {
                    A::SelectorKind::Computed(e) => self.visit_expr(e),
                    A::SelectorKind::Filter(es) => {
                        for e in es {
                            self.visit_expr(e);
                        }
                    }
                    A::SelectorKind::Name(_)
                    | A::SelectorKind::Qualified(_)
                    | A::SelectorKind::Descendants(_)
                    | A::SelectorKind::NullCond(_)
                    | A::SelectorKind::ApplyType(_) => {}
                }
            }
            A::SelectorKind::Filter(es) => {
                for e in es {
                    self.visit_expr(e);
                }
            }
            A::SelectorKind::Name(_) | A::SelectorKind::ApplyType(_) => {}
        }
    }
}

impl<'ast> Visit<'ast> for CaptureScan<'_> {
    fn visit_function_def(&mut self, f: &'ast A::FunctionDef) {
        let mut inner: HashSet<Symbol> = self.shadow().cloned().unwrap_or_default();
        inner.insert(Symbol::intern(CAP_INSIDE));
        if let Some(name) = &f.name {
            inner.insert(*name);
        }
        if let Some(body) = &f.body {
            for s in super::act_slots::collect_act_slots(&f.sig.params, body) {
                inner.insert(s.name);
            }
            self.shadow_stack.push(inner);
            for stmt in body {
                self.visit_stmt(stmt);
            }
            self.shadow_stack.pop();
        }
    }

    #[expect(
        clippy::too_many_lines,
        clippy::cognitive_complexity,
        reason = "exhaustive statement walk mirroring the reference AST"
    )]
    fn visit_stmt(&mut self, s: &'ast A::Stmt) {
        match &s.kind {
            A::StmtKind::Function(f) => self.visit_function_def(f),
            A::StmtKind::Block(ss) => {
                for x in ss {
                    self.visit_stmt(x);
                }
            }
            A::StmtKind::Var(v) => {
                for b in &v.bindings {
                    if let Some(e) = &b.init {
                        self.visit_expr(e);
                    }
                }
            }
            A::StmtKind::Expr(e)
            | A::StmtKind::Return { expr: Some(e), .. }
            | A::StmtKind::Throw(e)
            | A::StmtKind::DefaultXmlNamespace(e) => self.visit_expr(e),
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
                if let A::ForInBinding::Expr(e) = binding {
                    self.visit_expr(e);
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
            A::StmtKind::With { target, body } => {
                self.visit_expr(target);
                self.visit_stmt(body);
            }
            A::StmtKind::SuperCall { args, .. } => {
                for a in args {
                    self.visit_expr(a);
                }
            }
            // Labeled bodies were not descended by the hand walk
            // (no arm fell through to them); keep that pruning.
            A::StmtKind::Empty
            | A::StmtKind::Include(_)
            | A::StmtKind::UsePragma(_)
            | A::StmtKind::BinaryDef(_)
            | A::StmtKind::Import(_)
            | A::StmtKind::UseNamespace { .. }
            | A::StmtKind::Break { .. }
            | A::StmtKind::Continue { .. }
            | A::StmtKind::Class(_)
            | A::StmtKind::Interface(_)
            | A::StmtKind::Labeled { .. }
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
                let shadowed = self.shadow();
                if shadowed.is_some_and(|sh| sh.contains(CAP_INSIDE))
                    && self.declared.contains(name)
                    && !shadowed.is_some_and(|sh| sh.contains(name))
                {
                    self.out.insert(*name);
                }
            }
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
                self.cap_selector(selector);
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
            | A::ExprKind::Iterator(_) => {}
        }
    }
}
