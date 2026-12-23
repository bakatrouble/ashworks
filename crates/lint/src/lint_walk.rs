//! Traversal core for the AST walker in `lint_ast` (split
//! out for the 400-line cap; same `AstLinter` type): the
//! `Visit` implementation dispatching to the rule hooks.
//! Ported onto `ash_asc_parser::visit::Visit` in
//! (formerly the hand-written `stmt`/`expr` recursion); the
//! declaration-scoped context the old `Ctx` parameter
//! threaded is now the `ctx_stack` field (see `lint_ast`).
//!
//! Visitation order is preserved exactly from the hand
//! walker, including the places it differs from the
//! `walk_*` source order: `do-while` conditions walk
//! before bodies, and catch parameters / case bodies /
//! try bodies walk under a nested context. Order matters
//! beyond diagnostic text (diagnostics are sorted): the
//! empty-brace cursor and the formatter semicolon sinks
//! consume sites in visitation order.

use crate::lint_ast::{AstLinter, Ctx, Scope};
use crate::lint_checks;
use crate::lint_naming;
use crate::lint_scope;
use ash_asc_parser::ast::{
    Case, Catch, ClassDef, Expr, ForInBinding, ForInit, FunctionDef, Import, InterfaceDef,
    InterfaceMember, Package, Param, Program, Stmt, StmtKind, VarDef,
};
use ash_asc_parser::visit::Visit;

impl<'ast> Visit<'ast> for AstLinter<'_> {
    fn visit_program(&mut self, program: &'ast Program) {
        for package in &program.packages {
            self.visit_package(package);
        }
        self.package_name = None;
        self.push_ctx(Ctx::root(Scope::Package));
        for stmt in &program.statements {
            self.visit_stmt(stmt);
        }
        self.pop_ctx();
    }

    fn visit_package(&mut self, package: &'ast Package) {
        self.package_name = package.name.map(|q| q.to_string());
        if let Some(open) = self.first_open_brace_from(package.span.offset) {
            self.consume_pair(open);
        }
        self.push_ctx(Ctx::root(Scope::Package));
        for item in &package.items {
            self.visit_package_item(item);
        }
        self.pop_ctx();
    }

    /// Package-level imports: end-of-import position only
    /// (the wildcard-import check runs on statement-level
    /// imports in `visit_stmt`, as in the hand walker).
    fn visit_import(&mut self, import: &'ast Import) {
        self.check_import_end(import.span.offset);
    }

    #[expect(
        clippy::too_many_lines,
        clippy::cognitive_complexity,
        reason = "exhaustive statement mirror: one arm per statement kind, hand-walker order preserved"
    )]
    fn visit_stmt(&mut self, stmt: &'ast Stmt) {
        let ctx = self.ctx();
        match &stmt.kind {
            StmtKind::If {
                cond,
                then_branch,
                else_branch,
            } => {
                lint_checks::check_if_boolean(
                    self.opts,
                    self.out,
                    self.suppressions,
                    self.toks,
                    cond,
                );
                self.visit_expr(cond);
                self.visit_nested_stmt(then_branch);
                if let Some(other) = else_branch {
                    self.visit_nested_stmt(other);
                }
            }
            StmtKind::While { cond, body } => {
                self.visit_expr(cond);
                self.visit_nested_stmt(body);
            }
            StmtKind::DoWhile { body, cond } => {
                // Hand-walker order (cond first), not `walk_stmt`
                // source order: the empty-brace cursor and the
                // semicolon sinks consume in visitation order.
                self.visit_expr(cond);
                self.visit_nested_stmt(body);
                self.check_do_while_end(cond);
            }
            StmtKind::For {
                init,
                cond,
                step,
                body,
            } => {
                if let Some(init) = init {
                    self.visit_for_init(init);
                }
                if let Some(cond) = cond {
                    self.visit_expr(cond);
                }
                if let Some(step) = step {
                    self.visit_expr(step);
                }
                self.visit_nested_stmt(body);
            }
            StmtKind::ForIn {
                binding,
                target,
                body,
                ..
            } => {
                self.visit_for_in_binding(binding);
                self.visit_expr(target);
                self.visit_nested_stmt(body);
            }
            StmtKind::Switch { scrutinee, cases } => {
                lint_checks::check_switch_default(
                    self.opts,
                    self.out,
                    self.suppressions,
                    self.toks,
                    scrutinee,
                    cases,
                );
                self.visit_expr(scrutinee);
                for case in cases {
                    self.visit_case(case);
                }
            }
            StmtKind::Try {
                body,
                catches,
                finally,
            } => {
                self.visit_nested_stmt(body);
                for catch in catches {
                    self.visit_catch(catch);
                }
                if let Some(finally) = finally {
                    self.visit_nested_stmt(finally);
                }
            }
            StmtKind::Block(stmts) => {
                if stmts.is_empty() {
                    self.note_empty_block(ctx);
                }
                for stmt in stmts {
                    self.visit_nested_stmt(stmt);
                }
            }
            StmtKind::Import(import) => {
                lint_checks::check_wildcard_import(
                    self.opts,
                    self.out,
                    self.suppressions,
                    self.toks,
                    import,
                );
                self.visit_import(import);
            }
            StmtKind::Empty
            | StmtKind::Include(_)
            | StmtKind::UsePragma(_)
            | StmtKind::BinaryDef(_)
            | StmtKind::RawText(_)
            | StmtKind::Placeholder(_)
            | StmtKind::Comment(_)
            | StmtKind::Error(_) => {}
            StmtKind::Expr(expr) | StmtKind::DefaultXmlNamespace(expr) => {
                self.visit_expr(expr);
                self.check_stmt_end(expr.span.end());
            }
            StmtKind::Throw(expr) => {
                self.check_throw_restricted(expr);
                self.visit_expr(expr);
                self.check_stmt_end(expr.span.end());
            }
            StmtKind::UseNamespace { span, .. } => {
                self.check_stmt_end(span.end());
            }
            StmtKind::Break { label, span } | StmtKind::Continue { label, span } => {
                self.check_flow_end(span.offset, label.as_deref());
            }
            StmtKind::Var(def) => {
                self.check_var_end(def);
                self.visit_var_def(def);
            }
            StmtKind::Function(def) => self.function_entry(def, true, ctx),
            StmtKind::Class(def) => self.visit_class_def(def),
            StmtKind::Interface(def) => self.visit_interface_def(def),
            StmtKind::Return { expr, span } => {
                if let Some(expr) = expr {
                    self.visit_expr(expr);
                    self.check_stmt_end(expr.span.end());
                } else {
                    self.check_stmt_end(span.offset);
                }
            }
            StmtKind::Labeled { body, .. } => self.visit_nested_stmt(body),
            StmtKind::SuperCall { args, span } => {
                for arg in args {
                    self.visit_expr(arg);
                }
                if let Some(end) = self.matching_paren_end(span.offset) {
                    self.check_stmt_end(end);
                }
            }
            StmtKind::With { target, body } => {
                self.visit_expr(target);
                self.visit_nested_stmt(body);
            }
            StmtKind::NamespaceDef {
                name_span, value, ..
            } => match value {
                Some(value) => {
                    self.visit_expr(value);
                    self.check_stmt_end(value.span.end());
                }
                None => {
                    if let Some(name_span) = name_span {
                        self.check_stmt_end(name_span.end());
                    }
                }
            },
        }
    }

    fn visit_expr(&mut self, expr: &'ast Expr) {
        self.expr_entry(expr);
    }

    /// Reached only through `walk_*` paths that bypass the
    /// `visit_stmt`/`visit_expr` intercepts (none today);
    /// statement-context entry matches the hand walker.
    fn visit_function_def(&mut self, def: &'ast FunctionDef) {
        let ctx = self.ctx();
        self.function_entry(def, true, ctx);
    }

    fn visit_class_def(&mut self, def: &'ast ClassDef) {
        let entry = self.ctx();
        lint_naming::check_class_name(self.opts, self.out, self.suppressions, def);
        lint_scope::check_dynamic_class(self.opts, self.out, self.suppressions, def);
        if entry.scope == Scope::Package {
            lint_scope::check_missing_namespace(
                self.opts,
                self.out,
                self.suppressions,
                lint_scope::NsKind::Class,
                &def.attrs,
                &def.name,
                def.span,
            );
            self.check_asdoc(&def.attrs, def.span);
        }
        if let Some(open) = self.first_open_brace_from(def.span.offset) {
            self.consume_pair(open);
        }
        let was_in_class = self.in_class;
        let was_class_name = self.class_name.take();
        let was_class_fields = std::mem::replace(
            &mut self.class_fields,
            crate::lint_semantic::class_field_names(def),
        );
        self.in_class = true;
        self.class_name = Some(def.name.to_string());
        self.push_ctx(Ctx::root(Scope::Class));
        for member in &def.members {
            self.visit_stmt(member);
        }
        self.pop_ctx();
        self.in_class = was_in_class;
        self.class_name = was_class_name;
        self.class_fields = was_class_fields;
    }

    fn visit_interface_def(&mut self, def: &'ast InterfaceDef) {
        let entry = self.ctx();
        lint_naming::check_interface_name(self.opts, self.out, self.suppressions, def);
        if entry.scope == Scope::Package {
            lint_scope::check_missing_namespace(
                self.opts,
                self.out,
                self.suppressions,
                lint_scope::NsKind::Interface,
                &def.attrs,
                &def.name,
                def.span,
            );
            self.check_asdoc(&def.attrs, def.span);
        }
        if let Some(open) = self.first_open_brace_from(def.span.offset) {
            self.consume_pair(open);
        }
        for member in &def.members {
            self.visit_interface_member(member);
        }
    }

    fn visit_interface_member(&mut self, member: &'ast InterfaceMember) {
        match member {
            InterfaceMember::Method { sig, name_span, .. } => {
                if let Some(name_span) = name_span {
                    self.check_sig_end(sig, name_span.offset);
                }
                for param in &sig.params {
                    lint_naming::check_param_name(self.opts, self.out, self.suppressions, param);
                    self.visit_param(param);
                }
            }
            InterfaceMember::Init(stmts) => {
                self.push_ctx(Ctx::root(Scope::Other));
                for stmt in stmts {
                    self.visit_stmt(stmt);
                }
                self.pop_ctx();
            }
        }
    }

    fn visit_param(&mut self, param: &'ast Param) {
        if let Some(default) = &param.default {
            self.visit_expr(default);
        }
    }

    /// Binding checks need the enclosing `VarDef` (the hand
    /// walker threaded the pair), so this loops bindings
    /// directly instead of delegating to `visit_var_binding`
    /// (whose default stays unreachable: every `VarDef` entry
    /// — statement, for-init, for-in binding — dispatches
    /// here).
    fn visit_var_def(&mut self, def: &'ast VarDef) {
        let ctx = self.ctx();
        for binding in &def.bindings {
            self.var_binding(def, ctx, binding);
        }
    }

    fn visit_for_init(&mut self, init: &'ast ForInit) {
        match init {
            ForInit::Var(def) => {
                self.push_ctx(Ctx::nested());
                self.visit_var_def(def);
                self.pop_ctx();
            }
            ForInit::Expr(expr) => self.visit_expr(expr),
        }
    }

    fn visit_for_in_binding(&mut self, binding: &'ast ForInBinding) {
        match binding {
            ForInBinding::Var(def) => {
                self.push_ctx(Ctx::nested());
                self.visit_var_def(def);
                self.pop_ctx();
            }
            ForInBinding::Expr(expr) => self.visit_expr(expr),
        }
    }

    fn visit_case(&mut self, case: &'ast Case) {
        if let Some(value) = &case.value {
            self.visit_expr(value);
        }
        self.push_ctx(Ctx::nested());
        for stmt in &case.body {
            self.visit_stmt(stmt);
        }
        self.pop_ctx();
    }

    fn visit_catch(&mut self, catch: &'ast Catch) {
        self.visit_param(&catch.param);
        self.visit_nested_stmt(&catch.body);
    }
}
