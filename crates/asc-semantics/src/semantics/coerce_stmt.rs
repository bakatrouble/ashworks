//! Semantics: coercion-pass visitors driving the checks in
//! `coerce_walk.rs` (binary operands, assignments, returns,
//! non-literal local initializers). Ported onto
//! `ash_asc_parser::visit::Visit` in: the former hand-written
//! `walk_stmt`/`walk_expr` recursion (and the `coerce_ctrl` helpers)
//! are `CoerceVisitor` overrides; traversal order and diagnostic
//! emission are unchanged from the hand walks.

use super::coerce_walk::WalkState;
use super::core::Resolver;
use super::symbols::{Diagnostic, Severity};
use ash_asc_parser::ast::{Catch, Expr, ExprKind, FunctionDef, StmtKind, TypeRef, VarDef};
use ash_asc_parser::diag::AscCode;
use ash_asc_parser::visit::Visit;
use std::collections::HashMap;

/// Coercion-check visitor over one retained program.
pub(crate) struct CoerceVisitor<'r, 'c> {
    pub(crate) resolver: &'r mut Resolver,
    pub(crate) file: usize,
    pub(crate) state: WalkState<'c>,
}

impl CoerceVisitor<'_, '_> {
    fn walk_var_binding(&mut self, v: &VarDef) {
        for b in &v.bindings {
            let Some(init) = &b.init else { continue };
            self.visit_expr(init);
            // Non-literal initializers coerce to the declared type
            // (`ConstantEvaluator` variable-binding evaluation for
            // locals; the instance-initializer evaluation at
            // `ConstantEvaluator.java:3611` for class members).
            // Literal initializers (including `null`) are diagnosed
            // at collection (`check_implicit_coercion`). A class
            // member's outer coercion fires only in the
            // instance-initializer evaluation — the binding
            // evaluation's `checkDefaultValue` takes constants
            // only — so its initializer joins `no_dup_inits`: the
            // member-init duplication pass must not copy it.
            let in_class = !self.state.class_stack.is_empty() && self.state.fn_returns.is_empty();
            let literal = matches!(
                init.kind,
                ExprKind::Bool(_) | ExprKind::Str(_) | ExprKind::Number(_) | ExprKind::Null
            );
            if literal || self.state.with_depth > 0 {
                continue;
            }
            if let Some(ty) = &b.ty
                && let Some(actual) = self.resolver.infer_type(init, &self.state)
            {
                let expected = ty.qualified();
                let before = self.resolver.diagnostics.len();
                let fresh_new = matches!(init.kind, ExprKind::New { .. });
                self.resolver
                    .coerce_diag_at(self.file, &expected, &actual, init.span, false, fresh_new);
                if in_class && self.resolver.diagnostics.len() > before {
                    self.resolver.note_no_dup_init(self.file, init.id);
                }
            }
        }
    }

    fn walk_try(
        &mut self,
        body: &ash_asc_parser::ast::Stmt,
        catches: &[Catch],
        finally: Option<&ash_asc_parser::ast::Stmt>,
    ) {
        self.visit_stmt(body);
        for catch in catches {
            let mut locals = HashMap::new();
            if let Some(ty) = &catch.param.ty {
                locals.insert(catch.param.name.to_string(), ty.qualified());
            }
            self.state.locals.push(locals);
            self.visit_stmt(&catch.body);
            self.state.locals.pop();
        }
        if let Some(fin) = finally {
            self.visit_stmt(fin);
        }
    }
}

impl<'ast> Visit<'ast> for CoerceVisitor<'_, '_> {
    fn visit_program(&mut self, node: &'ast ash_asc_parser::ast::Program) {
        for pkg in &node.packages {
            self.state.current_package = pkg.name.map_or_default(|n| n.to_string());
            for item in &pkg.items {
                if let ash_asc_parser::ast::PackageItem::Stmt(stmt) = item {
                    self.visit_stmt(stmt);
                }
            }
        }
        self.state.current_package.clear();
        for stmt in &node.statements {
            self.visit_stmt(stmt);
        }
    }

    #[expect(
        clippy::too_many_lines,
        clippy::cognitive_complexity,
        reason = "one arm per statement kind mirroring the reference statement walk"
    )]
    fn visit_stmt(&mut self, node: &'ast ash_asc_parser::ast::Stmt) {
        match &node.kind {
            StmtKind::Block(stmts) => {
                for s in stmts {
                    self.visit_stmt(s);
                }
            }
            StmtKind::Empty
            | StmtKind::Include(_)
            | StmtKind::UsePragma(_)
            | StmtKind::BinaryDef(_)
            | StmtKind::Import(_)
            | StmtKind::UseNamespace { .. }
            | StmtKind::Break { .. }
            | StmtKind::Continue { .. }
            | StmtKind::RawText(_)
            | StmtKind::Placeholder(_)
            | StmtKind::Comment(_)
            | StmtKind::Error(_) => {}
            StmtKind::Expr(e) | StmtKind::Throw(e) | StmtKind::DefaultXmlNamespace(e) => {
                self.visit_expr(e);
            }
            StmtKind::Var(v) => self.walk_var_binding(v),
            StmtKind::Function(f) => self.visit_function_def(f),
            StmtKind::Class(c) => {
                self.state.class_stack.push(c.name.to_string());
                let mut methods: HashMap<String, String> = HashMap::new();
                let mut params: HashMap<String, Vec<String>> = HashMap::new();
                for m in &c.members {
                    if let StmtKind::Function(f) = &m.kind
                        && let Some(name) = &f.name
                    {
                        let ret = f
                            .sig
                            .return_type
                            .as_ref()
                            .map_or_else(|| "*".to_string(), TypeRef::qualified);
                        methods.insert(name.to_string(), ret);
                        params.insert(
                            name.to_string(),
                            super::inherit_provider::sig_param_types(&f.sig.params),
                        );
                    }
                }
                self.state.class_methods.push(methods);
                self.state.class_params.push(params);
                for m in &c.members {
                    self.visit_stmt(m);
                }
                self.state.class_params.pop();
                self.state.class_methods.pop();
                self.state.class_stack.pop();
            }
            StmtKind::Interface(i) => {
                self.state.class_stack.push(i.name.to_string());
                self.state.class_methods.push(HashMap::new());
                self.state.class_params.push(HashMap::new());
                for m in &i.members {
                    if let ash_asc_parser::ast::InterfaceMember::Init(stmts) = m {
                        for s in stmts {
                            self.visit_stmt(s);
                        }
                    }
                }
                self.state.class_params.pop();
                self.state.class_methods.pop();
                self.state.class_stack.pop();
            }
            StmtKind::If {
                cond,
                then_branch,
                else_branch,
            } => {
                self.visit_expr(cond);
                self.visit_stmt(then_branch);
                if let Some(other) = else_branch {
                    self.visit_stmt(other);
                }
            }
            // The hand walk evaluated `cond` before `body` for both
            // loop forms (do-while included); keep that order.
            StmtKind::While { cond, body } | StmtKind::DoWhile { body, cond } => {
                self.visit_expr(cond);
                self.visit_stmt(body);
            }
            StmtKind::For {
                init,
                cond,
                step,
                body,
            } => {
                match init {
                    Some(ash_asc_parser::ast::ForInit::Var(v)) => self.walk_var_binding(v),
                    Some(ash_asc_parser::ast::ForInit::Expr(e)) => self.visit_expr(e),
                    None => {}
                }
                if let Some(cond) = cond {
                    self.visit_expr(cond);
                }
                if let Some(step) = step {
                    self.visit_expr(step);
                }
                self.visit_stmt(body);
            }
            StmtKind::ForIn {
                binding,
                target,
                body,
                ..
            } => {
                match binding {
                    ash_asc_parser::ast::ForInBinding::Var(v) => self.walk_var_binding(v),
                    ash_asc_parser::ast::ForInBinding::Expr(e) => self.visit_expr(e),
                }
                self.visit_expr(target);
                self.visit_stmt(body);
            }
            StmtKind::Switch { scrutinee, cases } => {
                self.visit_expr(scrutinee);
                for case in cases {
                    if let Some(value) = &case.value {
                        self.visit_expr(value);
                    }
                    for s in &case.body {
                        self.visit_stmt(s);
                    }
                }
            }
            StmtKind::Try {
                body,
                catches,
                finally,
            } => self.walk_try(body, catches, finally.as_deref()),
            StmtKind::Return { expr, .. } => {
                if let Some(e) = expr {
                    self.visit_expr(e);
                    if self.state.with_depth == 0
                        && let Some(Some(expected)) = self.state.fn_returns.last()
                        && !expected.is_any()
                        && !expected.is_void()
                    {
                        // Negative literal into `uint`: the Lint
                        // return check's uint branch
                        // (`LintEvaluator.java:1638-1644`).
                        if expected.is_name("uint")
                            && super::coerce_walk::is_negative_number_literal(e)
                        {
                            self.resolver.diagnostics.push(Diagnostic {
                                path: self.resolver.files[self.file].clone(),
                                message: "Negative value used where a uint (non-negative) value is expected.".to_string(),
                                span: e.span,
                                severity: Severity::Warning,
                                code: AscCode::NegativeUintLiteral,
                            });
                        } else if let Some(actual) = self.resolver.infer_type(e, &self.state) {
                            self.resolver.coerce_diag_at(
                                self.file,
                                &expected.qualified(),
                                &actual,
                                e.span,
                                true,
                                false,
                            );
                        }
                    }
                }
            }
            StmtKind::Labeled { body, .. } => self.visit_stmt(body),
            StmtKind::SuperCall { args, .. } => {
                for a in args {
                    self.visit_expr(a);
                }
            }
            StmtKind::With { target, body } => {
                self.visit_expr(target);
                self.state.with_depth += 1;
                self.visit_stmt(body);
                self.state.with_depth -= 1;
            }
            StmtKind::NamespaceDef { value, .. } => {
                if let Some(v) = value {
                    self.visit_expr(v);
                }
            }
        }
    }

    fn visit_function_def(&mut self, node: &'ast FunctionDef) {
        let mut locals: HashMap<String, String> = HashMap::new();
        for p in &node.sig.params {
            if let Some(ty) = &p.ty {
                locals.insert(p.name.to_string(), ty.qualified());
            }
        }
        if let Some(body) = &node.body {
            let mut precollect = super::coerce_walk::PrecollectVisitor {
                locals: &mut locals,
            };
            for stmt in body {
                precollect.visit_stmt(stmt);
            }
        }
        self.state.locals.push(locals);
        self.state.fn_returns.push(node.sig.return_type.clone());
        for p in &node.sig.params {
            if let Some(default) = &p.default {
                self.visit_expr(default);
            }
        }
        if let Some(body) = &node.body {
            for s in body {
                self.visit_stmt(s);
            }
        }
        self.state.fn_returns.pop();
        self.state.locals.pop();
    }

    fn visit_expr(&mut self, node: &'ast Expr) {
        self.walk_expr_inner(node);
    }
}
