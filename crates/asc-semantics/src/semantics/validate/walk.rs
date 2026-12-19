use std::collections::HashMap;

use asc_parser::ast::{Expr, ExprKind, Stmt, StmtKind, TypeExpression};

use super::CheckDiagnostic;
use super::checks::FileChecks;
use super::tables::simple_name;

/// Statement/expression walker carrying locals + class context.
pub(crate) struct Walker<'a, 'b> {
    pub(crate) checks: &'a mut FileChecks<'b>,
    pub(crate) out: &'a mut Vec<CheckDiagnostic>,
    pub(crate) warns: &'a mut Vec<CheckDiagnostic>,
    pub(crate) class_stack: Vec<String>,
    pub(crate) locals_stack: Vec<HashMap<String, String>>,
    pub(crate) with_depth: u32,
    /// Enclosing loop / switch counts + statement labels (jump targets).
    pub(crate) loop_depth: u32,
    pub(crate) switch_depth: u32,
    pub(crate) labels: Vec<String>,
}

impl Walker<'_, '_> {
    pub(crate) fn stmt_package(&mut self, package: &str, stmt: &Stmt) {
        match &stmt.kind {
            StmtKind::Class(c) => {
                self.class_stack.push(c.name.clone());
                for m in &c.members {
                    self.stmt(package, m);
                }
                self.class_stack.pop();
            }
            _ => self.stmt(package, stmt),
        }
    }

    #[allow(
        clippy::cognitive_complexity,
        clippy::too_many_lines,
        reason = "exhaustive AST mirror: one arm per statement shape, like the sibling collectors"
    )]
    pub(crate) fn stmt(&mut self, package: &str, stmt: &Stmt) {
        match &stmt.kind {
            StmtKind::Block(stmts) => {
                for s in stmts {
                    self.stmt(package, s);
                }
            }
            StmtKind::Empty
            | StmtKind::Include(_)
            | StmtKind::UsePragma(_)
            | StmtKind::BinaryDef(_)
            | StmtKind::Interface(_)
            | StmtKind::Import(_)
            | StmtKind::UseNamespace { .. }
            | StmtKind::Error(_) => {}
            StmtKind::Break { label, span } => {
                self.check_jump(label.as_deref(), *span, true);
            }
            StmtKind::Continue { label, span } => {
                self.check_jump(label.as_deref(), *span, false);
            }
            StmtKind::Expr(e) => {
                self.check_bare_function_stmt(package, e);
                self.expr(package, e);
            }
            StmtKind::Throw(e) | StmtKind::DefaultXmlNamespace(e) => {
                self.expr(package, e);
            }
            StmtKind::Var(v) => {
                for b in &v.bindings {
                    if let Some(init) = &b.init {
                        self.expr(package, init);
                    }
                    let inferred = b.init.as_ref().and_then(|e| self.infer_new(e));
                    let ty = b.ty.as_ref().map(TypeExpression::qualified).or(inferred);
                    if let Some(ty) = ty {
                        self.declare(&b.name, ty);
                    }
                }
            }
            StmtKind::Function(f) => {
                self.locals_stack.push(HashMap::new());
                let saved = (self.loop_depth, self.switch_depth, self.labels.clone());
                self.loop_depth = 0;
                self.switch_depth = 0;
                self.labels.clear();
                for p in &f.sig.params {
                    let ty =
                        p.ty.as_ref()
                            .map_or_else(|| "*".to_string(), TypeExpression::qualified);
                    self.declare(&p.name, ty);
                    if let Some(default) = &p.default {
                        self.expr(package, default);
                    }
                }
                if let Some(body) = &f.body {
                    for s in body {
                        self.stmt(package, s);
                    }
                }
                self.loop_depth = saved.0;
                self.switch_depth = saved.1;
                self.labels = saved.2;
                self.locals_stack.pop();
            }
            StmtKind::Class(c) => {
                self.class_stack.push(c.name.clone());
                for m in &c.members {
                    self.stmt(package, m);
                }
                self.class_stack.pop();
            }
            StmtKind::If {
                cond,
                then_branch,
                else_branch,
            } => {
                self.expr(package, cond);
                self.stmt(package, then_branch);
                if let Some(e) = else_branch {
                    self.stmt(package, e);
                }
            }
            StmtKind::While { cond, body } => {
                self.expr(package, cond);
                self.loop_depth += 1;
                self.stmt(package, body);
                self.loop_depth -= 1;
            }
            StmtKind::DoWhile { body, cond } => {
                self.loop_depth += 1;
                self.stmt(package, body);
                self.loop_depth -= 1;
                self.expr(package, cond);
            }
            StmtKind::For {
                init,
                cond,
                step,
                body,
            } => {
                if let Some(init) = init {
                    match init {
                        asc_parser::ast::ForInit::Var(v) => {
                            for b in &v.bindings {
                                if let Some(init) = &b.init {
                                    self.expr(package, init);
                                }
                                let ty =
                                    b.ty.as_ref()
                                        .map_or_else(|| "*".to_string(), TypeExpression::qualified);
                                self.declare(&b.name, ty);
                            }
                        }
                        asc_parser::ast::ForInit::Expr(e) => self.expr(package, e),
                    }
                }
                if let Some(cond) = cond {
                    self.expr(package, cond);
                }
                if let Some(step) = step {
                    self.expr(package, step);
                }
                self.loop_depth += 1;
                self.stmt(package, body);
                self.loop_depth -= 1;
            }
            StmtKind::ForIn {
                binding,
                target,
                body,
                ..
            } => {
                match binding {
                    asc_parser::ast::ForInBinding::Var(v) => {
                        for b in &v.bindings {
                            self.declare(&b.name, "*".to_string());
                        }
                    }
                    asc_parser::ast::ForInBinding::Expr(e) => self.expr(package, e),
                }
                self.expr(package, target);
                self.loop_depth += 1;
                self.stmt(package, body);
                self.loop_depth -= 1;
            }
            StmtKind::Switch { scrutinee, cases } => {
                self.expr(package, scrutinee);
                self.switch_depth += 1;
                for c in cases {
                    if let Some(v) = &c.value {
                        self.expr(package, v);
                    }
                    for s in &c.body {
                        self.stmt(package, s);
                    }
                }
                self.switch_depth -= 1;
            }
            StmtKind::Try {
                body,
                catches,
                finally,
            } => {
                self.stmt(package, body);
                for c in catches {
                    self.locals_stack.push(HashMap::new());
                    let ty = c
                        .param
                        .ty
                        .as_ref()
                        .map_or_else(|| "*".to_string(), TypeExpression::qualified);
                    self.declare(&c.param.name, ty);
                    self.stmt(package, &c.body);
                    self.locals_stack.pop();
                }
                if let Some(f) = finally {
                    self.stmt(package, f);
                }
            }
            StmtKind::Return { expr: e, .. } => {
                if let Some(e) = e {
                    self.expr(package, e);
                }
            }
            StmtKind::Labeled { label, body } => {
                self.labels.push(label.clone());
                self.stmt(package, body);
                self.labels.pop();
            }
            StmtKind::SuperCall { args, .. } => {
                for a in args {
                    self.expr(package, a);
                }
            }
            StmtKind::With { target, body } => {
                self.expr(package, target);
                self.with_depth += 1;
                self.stmt(package, body);
                self.with_depth -= 1;
            }
            StmtKind::NamespaceDef { value, .. } => {
                if let Some(v) = value {
                    self.expr(package, v);
                }
            }
        }
    }

    /// `new C(...)` class name for locals inference (same-file classes only
    /// when the callee is a bare identifier).
    pub(crate) fn infer_new(&self, e: &Expr) -> Option<String> {
        if let ExprKind::New { callee, .. } = &e.kind
            && let ExprKind::Ident(name) = &callee.kind
        {
            let simple = simple_name(name).to_string();
            if self.checks.tables.classes.iter().any(|c| c.name == simple) {
                return Some(name.clone());
            }
        }
        None
    }

    #[allow(
        clippy::cognitive_complexity,
        clippy::too_many_lines,
        reason = "exhaustive AST mirror: one arm per expression shape"
    )]
    pub(crate) fn expr(&mut self, package: &str, e: &Expr) {
        match &e.kind {
            ExprKind::Null
            | ExprKind::Bool(_)
            | ExprKind::Number(_)
            | ExprKind::Str(_)
            | ExprKind::Regex { .. }
            | ExprKind::Error(_)
            | ExprKind::This
            | ExprKind::Super
            | ExprKind::Ident(_)
            | ExprKind::Qualified(_) => {}
            ExprKind::Xml { parts, .. } => {
                for p in parts {
                    if let asc_parser::ast::XmlPart::Expr(x) = p {
                        self.expr(package, x);
                    }
                }
            }
            ExprKind::Vector { items, .. } | ExprKind::Paren(items) => {
                for i in items {
                    self.expr(package, i);
                }
            }
            ExprKind::Box(x)
            | ExprKind::ToObject(x)
            | ExprKind::Coerce { expr: x, .. }
            | ExprKind::Delete(x)
            | ExprKind::Void(x)
            | ExprKind::Unary { operand: x, .. } => self.expr(package, x),
            ExprKind::Iterator(it) => {
                self.expr(package, &it.object);
                self.expr(package, &it.index);
            }
            ExprKind::Array(items) => {
                self.checks.arrays.push(e.span);
                for i in items {
                    self.expr(package, i);
                }
            }
            ExprKind::Object(fields) => {
                for (_, v) in fields {
                    self.expr(package, v);
                }
            }
            ExprKind::Function(f) => {
                self.locals_stack.push(HashMap::new());
                for p in &f.sig.params {
                    let ty =
                        p.ty.as_ref()
                            .map_or_else(|| "*".to_string(), TypeExpression::qualified);
                    self.declare(&p.name, ty);
                }
                if let Some(body) = &f.body {
                    for s in body {
                        self.stmt(package, s);
                    }
                }
                self.locals_stack.pop();
            }
            ExprKind::Member { base, selector } => {
                self.expr(package, base);
                self.walk_selector(package, selector);
                self.check_access(base, selector);
            }
            ExprKind::Call { callee, args } => {
                self.expr_callee(package, callee);
                for a in args {
                    self.expr(package, a);
                }
                if self.with_depth == 0 {
                    self.check_call(package, callee, args);
                }
            }
            ExprKind::New { callee, args } => {
                // `new I()` where `I` is a known interface (and no class
                // shares the name): reference `kError_InterfacesCannotBeInstantiated`.
                if let ExprKind::Ident(name) = &callee.kind {
                    let simple = simple_name(name);
                    let is_class = self.checks.tables.classes.iter().any(|c| c.name == simple);
                    let is_iface = self
                        .checks
                        .tables
                        .interfaces
                        .iter()
                        .any(|i| i.name == simple);
                    if is_iface && !is_class {
                        self.checks.push(
                            callee.span,
                            "Interfaces cannot be instantiated with the new operator.".to_string(),
                            self.out,
                        );
                    }
                }
                self.expr(package, callee);
                for a in args {
                    self.expr(package, a);
                }
            }
            ExprKind::Assign { target, value, .. } => {
                // The target member keeps its own access check via `Member`.
                if !matches!(target.kind, ExprKind::Member { .. }) {
                    self.expr(package, target);
                } else if let ExprKind::Member { base, selector } = &target.kind {
                    self.expr(package, base);
                    self.walk_selector(package, selector);
                    self.check_access(base, selector);
                }
                self.expr(package, value);
            }
            ExprKind::Binary { left, right, .. } => {
                self.expr(package, left);
                self.expr(package, right);
            }
            ExprKind::Conditional {
                cond,
                then_branch,
                else_branch,
            } => {
                self.expr(package, cond);
                self.expr(package, then_branch);
                self.expr(package, else_branch);
            }
            ExprKind::As { value, .. }
            | ExprKind::Is { value, .. }
            | ExprKind::InstanceOf { value, .. } => {
                self.expr(package, value);
            }
        }
    }
}
