//! Semantics: Collection: statements.

use super::collect_visit::CollectVisitor;
use super::core::{Use, UseKind};
use super::symbols::{BindingKind, ScopeKind};
use asc_parser::ast::{FunctionDef, Stmt, StmtKind};
use asc_parser::lexer::Span;

impl CollectVisitor<'_> {
    pub(crate) fn collect_block(&mut self, stmts: &[Stmt]) {
        for stmt in stmts {
            self.collect_stmt(stmt);
        }
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one walk over binding/params/body mirroring the reference function evaluation"
    )]
    pub(crate) fn collect_function(&mut self, f: &FunctionDef) {
        let file = self.file;
        let scope = self.scope;
        if let Some(name) = &f.name {
            let target = self.resolver.hoist_scope(scope);
            // Constructors default to public: no warning (`:1866`).
            let is_ctor = self
                .resolver
                .enclosing
                .last()
                .is_some_and(|c| c.name == *name);
            if !is_ctor {
                self.resolver.warn_missing_namespace_decl(
                    file,
                    target,
                    "function",
                    name,
                    &f.attrs,
                    f.name_span.unwrap_or(f.span),
                );
            }
            self.resolver.check_dup_function(file, target, f);
            // Collisions with non-function definitions at package/class
            // level are the duplicate-function error; fn-vs-fn above.
            if matches!(
                self.resolver.scopes[target.0].kind,
                ScopeKind::Package | ScopeKind::Class
            ) {
                self.resolver.check_dup_function_def(file, target, f);
            }
            self.resolver.bind(
                target,
                name,
                BindingKind::Function,
                f.name_span.unwrap_or(f.span),
            );
        }
        self.resolver
            .collect_def_namespaces(file, scope, &f.attrs, f.span);
        if self.resolver.scopes[scope.0].kind == ScopeKind::Package
            && let Some(pkg) = self.resolver.scopes[scope.0].package.clone()
            && let Some(name) = &f.name
            && let Some(symbols) = self.resolver.packages.get_mut(&pkg)
        {
            symbols.functions.insert(name.to_string(), f.id);
        }
        let fn_scope = self
            .resolver
            .push_scope(ScopeKind::Function, scope, None, file);
        let saved_scope = self.scope;
        self.scope = fn_scope;
        self.resolver
            .fn_ctxs
            .push(super::super_context::FnCtx::for_def(
                f,
                self.resolver.enclosing.last().map(|ctx| ctx.name.as_str()),
            ));
        for p in &f.sig.params {
            // Typed rest must be `Array` (`ConstantEvaluator.java:3236-3242`, 1140).
            if p.rest
                && let Some(ty) = &p.ty
                && ty.base != "Array"
            {
                // Reference points at `RestParameterNode.pos` (at `)`,
                // mark-derived); with no space before `)` the type end is it.
                let name_span = Span {
                    offset: ty.span.offset + ty.span.len,
                    len: 0,
                    line: ty.span.line,
                    column: ty.span.column + u32::try_from(ty.span.len).unwrap_or(u32::MAX),
                };
                self.resolver.diagnostics.push(super::symbols::Diagnostic {
                    path: self.resolver.files[file].clone(),
                    message: format!(
                        "Parameters specified after the ...rest parameter definition keyword can only be an Array data type.{}",
                        super::util::position_trailer(&name_span)
                    ),
                    span: name_span,
                    severity: super::symbols::Severity::Error,
                    code: asc_parser::diag::AscCode::Uncoded,
                });
            }
            if p.ty.is_none() && !p.rest {
                self.resolver.warn_missing_param_type(file, p.span, &p.name);
            }
            self.resolver
                .check_dup_param(file, fn_scope, &p.name, p.span);
            self.resolver
                .bind(fn_scope, &p.name, BindingKind::Param, p.span);
            self.resolver
                .record_decl(file, fn_scope, &p.name, p.ty.as_ref());
            if let Some(ty) = &p.ty {
                self.resolver
                    .collect_type(file, fn_scope, ty, UseKind::Type);
            }
            if let Some(default) = &p.default {
                self.collect_expr(default);
                self.resolver
                    .check_param_default(file, fn_scope, p.ty.as_ref(), default);
                let inferred = self.resolver.infer_value_type(fn_scope, default);
                self.resolver.narrow_flow(fn_scope, &p.name, inferred);
            }
        }
        // Missing return-type annotation (`LintEvaluator.java:2026`).
        let is_ctor = f.name.as_ref().is_some_and(|name| {
            self.resolver
                .enclosing
                .last()
                .is_some_and(|c| c.name == *name)
        });
        if f.sig.return_type.is_none()
            && !is_ctor
            && let Some(span) = f.sig.no_return_span
        {
            let display = f.name.as_deref().unwrap_or("anonymous");
            self.resolver.warn_missing_return_type(file, span, display);
        }
        if let Some(ret) = &f.sig.return_type {
            self.resolver
                .collect_type(file, fn_scope, ret, UseKind::Type);
        }
        self.resolver.fn_returns.push(
            f.sig
                .return_type
                .as_ref()
                .map(asc_parser::ast::TypeExpression::qualified),
        );
        if let Some(body) = &f.body {
            self.collect_block(body);
        }
        self.resolver.check_missing_return(file, f);
        self.resolver.fn_returns.pop();
        self.resolver.fn_ctxs.pop();
        self.scope = saved_scope;
    }

    #[allow(
        clippy::too_many_lines,
        reason = "one match arm per statement shape mirroring the reference AST walk"
    )]
    pub(crate) fn collect_stmt(&mut self, stmt: &Stmt) {
        let file = self.file;
        let scope = self.scope;
        match &stmt.kind {
            StmtKind::Block(stmts) => self.collect_block(stmts),
            StmtKind::Empty
            | StmtKind::Break { .. }
            | StmtKind::Continue { .. }
            | StmtKind::Include(_)
            | StmtKind::UsePragma(_)
            | StmtKind::BinaryDef(_)
            | StmtKind::Error(_) => {}
            StmtKind::Expr(e) | StmtKind::Throw(e) | StmtKind::DefaultXmlNamespace(e) => {
                self.collect_expr(e);
            }
            StmtKind::Var(v) => self.collect_var(v, false),
            StmtKind::Function(f) => self.collect_function(f),
            StmtKind::Class(c) => self.collect_class(c),
            StmtKind::Interface(i) => self.collect_interface(i),
            StmtKind::If {
                cond,
                then_branch,
                else_branch,
            } => self.collect_if(cond, then_branch, else_branch.as_deref()),
            StmtKind::While { cond, body } => {
                self.resolver.check_assign_in_cond(file, scope, cond);
                self.collect_expr(cond);
                self.collect_stmt(body);
            }
            StmtKind::DoWhile { body, cond } => {
                self.collect_stmt(body);
                self.resolver.check_assign_in_cond(file, scope, cond);
                self.collect_expr(cond);
            }
            StmtKind::For {
                init,
                cond,
                step,
                body,
            } => self.collect_for(init.as_ref(), cond.as_ref(), step.as_ref(), body),
            StmtKind::ForIn {
                binding,
                target,
                body,
                ..
            } => self.collect_for_in(binding, target, body),
            StmtKind::Switch { scrutinee, cases } => {
                self.collect_expr(scrutinee);
                for c in cases {
                    if let Some(v) = &c.value {
                        self.collect_expr(v);
                    }
                    self.collect_block(&c.body);
                }
            }
            StmtKind::Try {
                body,
                catches,
                finally,
            } => {
                self.collect_try(body, catches, finally.as_deref());
            }
            StmtKind::Return { expr: e, .. } => {
                if let Some(e) = e {
                    self.collect_expr(e);
                    self.resolver.check_return_value(file, e);
                }
            }
            StmtKind::Labeled { body, .. } => self.collect_stmt(body),
            StmtKind::Import(import) => self.collect_import(import),
            StmtKind::UseNamespace { name, span } => {
                self.resolver.uses.push(Use {
                    path: name.to_string(),
                    span: *span,
                    scope,
                    kind: UseKind::UseDirective,
                    receiver: None,
                    node: None,
                    file,
                });
            }
            StmtKind::SuperCall { args, span } => {
                self.resolver.note_super_stmt_use(file, scope, *span);
                for arg in args {
                    self.collect_expr(arg);
                }
            }
            StmtKind::With { target, body } => {
                self.collect_expr(target);
                let with_scope = self.resolver.push_scope(ScopeKind::With, scope, None, file);
                let saved_scope = self.scope;
                self.scope = with_scope;
                self.collect_stmt(body);
                self.scope = saved_scope;
            }
            StmtKind::NamespaceDef {
                name,
                name_span,
                value,
                ..
            } => {
                self.collect_namespace(stmt, name, *name_span, value.as_ref());
            }
        }
    }
}
