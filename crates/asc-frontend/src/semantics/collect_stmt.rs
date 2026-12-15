//! Semantics: Collection: statements.

use super::core::{Resolver, Use, UseKind};
use super::symbols::{BindingKind, ItemInfo, ScopeId, ScopeKind};
use super::util::{qualify, stmt_span};
use crate::ast::{Expr, ExprKind, FunctionDef, InterfaceDef, InterfaceMember, Stmt, VarDef};
use crate::lexer::Span;
use std::collections::{HashMap, HashSet};

impl Resolver {
    /// `var`/`const` bindings.
    ///
    /// `from_for_init` marks `for (var i …)` / `for (var k in …)` bindings:
    /// they never warn as duplicates themselves (the Java `LintEvaluator`
    /// warns on a repeated initializer, which this port does not mirror).
    /// They still bind, so a later explicit `var` redeclare can warn.
    pub(crate) fn collect_var(
        &mut self,
        file: usize,
        scope: ScopeId,
        v: &VarDef,
        from_for_init: bool,
    ) {
        let target = self.hoist_scope(scope);
        let mut seen_here = HashSet::new();
        self.collect_def_namespaces(file, scope, &v.attrs, v.span);
        for b in &v.bindings {
            // `LintEvaluator` missing-namespace warning precedes the
            // no-type warning on the same binding (reference order).
            self.warn_missing_namespace_decl(file, target, "var", &b.name, &v.attrs, b.span);
            // `LintEvaluator` id 1009: every untyped `var` binding warns
            // (`node.variable.no_anno`), in `for`/`for each` headers too.
            if b.ty.is_none() {
                self.warn_missing_type(file, b.span, &b.name);
            }
            // Same-statement repeats (`var d, d`) warn directly; repeats
            // of an earlier statement warn via the scope check. At
            // package level a repeat is the reference's conflict error
            // instead of the duplicate-variable warning.
            if !from_for_init {
                let at_package = self.scopes[target.0].kind == ScopeKind::Package;
                if at_package {
                    self.check_conflict_var(file, target, &b.name, b.span);
                } else if seen_here.insert(b.name.clone()) {
                    self.check_dup_var(file, target, &b.name, b.span, b.span);
                } else {
                    self.warn_duplicate_variable(file, b.span);
                }
            }
            let kind = if v.is_const {
                BindingKind::Const
            } else {
                BindingKind::Var
            };
            self.bind(target, &b.name, kind, b.span);
            self.record_decl(file, target, &b.name, b.ty.as_ref());
            if self.scopes[scope.0].kind == ScopeKind::Package
                && let Some(pkg) = self.scopes[scope.0].package.clone()
                && let Some(symbols) = self.packages.get_mut(&pkg)
            {
                symbols.variables.insert(b.name.clone(), v.span);
            }
            if let Some(ty) = &b.ty {
                self.collect_type(file, scope, ty, UseKind::Type);
            }
            if let Some(init) = &b.init {
                self.collect_expr(file, scope, init);
                // Class-member initializers evaluate twice in the
                // reference (`ConstantEvaluator.java:2636` + `:3611`):
                // record the range for finish-time duplication. Locals
                // (`ActivationBuilder` slots) skip the binding
                // evaluation (`ConstantEvaluator.java:2627-2629`).
                if self.scopes[target.0].kind == ScopeKind::Class {
                    self.member_init_ranges
                        .push((file, init.span.offset, init.span.end()));
                }
                if let Some(ty) = &b.ty {
                    let at_class = self.scopes[target.0].kind == ScopeKind::Class;
                    self.check_implicit_coercion(file, ty, init, at_class);
                }
                // `var w = new Widget();` narrows `w` to `Widget`
                // when the declaration is absent or `*`.
                let inferred = self.infer_value_type(scope, init);
                self.narrow_flow(scope, &b.name, inferred);
            }
        }
    }

    /// Function declarations: bindings, params, body.
    fn collect_function(&mut self, file: usize, scope: ScopeId, f: &FunctionDef) {
        if let Some(name) = &f.name {
            let target = self.hoist_scope(scope);
            // Constructors default to public: no warning
            // (`LintEvaluator.java:1866-1869`).
            let is_ctor = self.enclosing.last().is_some_and(|c| c.name == *name);
            if !is_ctor {
                self.warn_missing_namespace_decl(
                    file,
                    target,
                    "function",
                    name,
                    &f.attrs,
                    f.name_span.unwrap_or(f.span),
                );
            }
            self.check_dup_function(file, target, f);
            // Collisions with non-function definitions (class/var/…)
            // at package/class level are the reference's duplicate
            // function error; function-vs-function stays with the
            // accessor-aware check above.
            if matches!(
                self.scopes[target.0].kind,
                ScopeKind::Package | ScopeKind::Class
            ) {
                self.check_dup_function_def(file, target, f);
            }
            self.bind(
                target,
                name,
                BindingKind::Function,
                f.name_span.unwrap_or(f.span),
            );
        }
        self.collect_def_namespaces(file, scope, &f.attrs, f.span);
        if self.scopes[scope.0].kind == ScopeKind::Package
            && let Some(pkg) = self.scopes[scope.0].package.clone()
            && let Some(name) = &f.name
            && let Some(symbols) = self.packages.get_mut(&pkg)
        {
            symbols.functions.insert(name.clone(), f.span);
        }
        let fn_scope = self.push_scope(ScopeKind::Function, scope, None);
        for p in &f.sig.params {
            // Typed rest parameters must be `Array`
            // (`ConstantEvaluator` `PreprocessDefinitionTypeInfo` for
            // `RestParameterNode`, `ConstantEvaluator.java:3236-3242`,
            // `kError_InvalidRestDecl` 1140).
            if p.rest
                && let Some(ty) = &p.ty
                && ty.base != "Array"
            {
                // The reference points at the signature position
                // (`RestParameterNode.pos` at the `)`):
                // `node.pos()` after the type, mark-derived like the
                // return-type warning. With no space before `)` the
                // type end is exactly that position.
                let name_span = Span {
                    offset: ty.span.offset + ty.span.len,
                    len: 0,
                    line: ty.span.line,
                    column: ty.span.column + u32::try_from(ty.span.len).unwrap_or(u32::MAX),
                };
                self.diagnostics.push(super::symbols::Diagnostic {
                    path: self.files[file].clone(),
                    message: format!(
                        "Parameters specified after the ...rest parameter definition keyword can only be an Array data type.{}",
                        super::util::position_trailer(&name_span)
                    ),
                    span: name_span,
                    severity: super::symbols::Severity::Error,
                    code: crate::diag::AscCode::Uncoded,
                });
            }
            if p.ty.is_none() && !p.rest {
                self.warn_missing_param_type(file, p.span, &p.name);
            }
            self.check_dup_param(file, fn_scope, &p.name, p.span);
            self.bind(fn_scope, &p.name, BindingKind::Param, f.span);
            self.record_decl(file, fn_scope, &p.name, p.ty.as_ref());
            if let Some(ty) = &p.ty {
                self.collect_type(file, fn_scope, ty, UseKind::Type);
            }
            if let Some(default) = &p.default {
                self.collect_expr(file, fn_scope, default);
                self.check_param_default(file, fn_scope, p.ty.as_ref(), default);
                let inferred = self.infer_value_type(fn_scope, default);
                self.narrow_flow(fn_scope, &p.name, inferred);
            }
        }
        // Missing return-type annotation (`LintEvaluator.java:2026`):
        // after the parameter warnings (signature traversal order),
        // constructors exempt.
        let is_ctor = f
            .name
            .as_ref()
            .is_some_and(|name| self.enclosing.last().is_some_and(|c| c.name == *name));
        if f.sig.return_type.is_none()
            && !is_ctor
            && let Some(span) = f.sig.no_return_span
        {
            let display = f.name.as_deref().unwrap_or("anonymous");
            self.warn_missing_return_type(file, span, display);
        }
        if let Some(ret) = &f.sig.return_type {
            self.collect_type(file, fn_scope, ret, UseKind::Type);
        }
        self.fn_returns.push(
            f.sig
                .return_type
                .as_ref()
                .map(crate::ast::TypeExpression::qualified),
        );
        if let Some(body) = &f.body {
            self.collect_block(file, fn_scope, body);
        }
        self.check_missing_return(file, f);
        self.fn_returns.pop();
    }

    /// Interface declarations and member signatures.
    fn collect_interface(&mut self, file: usize, scope: ScopeId, i: &InterfaceDef) {
        let target = self.hoist_scope(scope);
        self.check_dup_interface(file, target, &i.name, i.name_span.unwrap_or(i.span));
        self.bind(
            target,
            &i.name,
            BindingKind::Interface,
            i.name_span.unwrap_or(i.span),
        );
        self.collect_def_namespaces(file, scope, &i.attrs, i.span);
        let mut info = ItemInfo {
            fqname: qualify(self.scopes[scope.0].package.as_deref(), &i.name),
            file,
            base: None,
            interfaces: Vec::new(),
            bases: i
                .bases
                .iter()
                .map(crate::ast::TypeExpression::qualified)
                .collect(),
            members: HashMap::new(),
            member_details: Vec::new(),
            is_namespace: false,
            is_dynamic: false,
            is_final: false,
            span: i.span,
        };
        let iface_package = self.scopes[scope.0].package.clone().unwrap_or_default();
        let iface_colon = if iface_package.is_empty() {
            i.name.clone()
        } else {
            format!("{iface_package}:{}", i.name)
        };
        for m in &i.members {
            if let InterfaceMember::Method {
                name, sig, attrs, ..
            } = m
            {
                self.collect_def_namespaces(file, scope, attrs, i.span);
                if let Some(n) = name {
                    info.members.insert(n.clone(), i.span);
                    // Interface traits live under the interface namespace
                    // (`FlowAnalyzer.java:6337-6356` scan): accessors by
                    // their `get`/`set` attribute markers.
                    info.member_details.push(crate::typed::MemberDetail {
                        name: n.clone(),
                        namespaces: vec![crate::typed::NamespaceView {
                            kind: crate::typed::NsKind::Custom,
                            uri: iface_colon.clone(),
                        }],
                        has_get: !attrs.iter().any(|a| a == "set"),
                        has_set: attrs.iter().any(|a| a == "set"),
                        has_method: !attrs.iter().any(|a| a == "get" || a == "set"),
                        is_static: false,
                        is_const: false,
                        param_types: super::inherit_provider::sig_param_types(&sig.params),
                        value_type: sig
                            .return_type
                            .as_ref()
                            .map(crate::ast::TypeExpression::qualified),
                    });
                }
                for p in &sig.params {
                    if p.ty.is_none() && !p.rest {
                        self.warn_missing_param_type(file, p.span, &p.name);
                    }
                    if let Some(ty) = &p.ty {
                        self.collect_type(file, scope, ty, UseKind::Type);
                    }
                }
                if let Some(ret) = &sig.return_type {
                    self.collect_type(file, scope, ret, UseKind::Type);
                } else if let (Some(n), Some(span)) = (name, sig.no_return_span) {
                    self.warn_missing_return_type(file, span, n);
                }
            }
        }
        for b in &i.bases {
            self.collect_type(file, scope, b, UseKind::Base);
        }
        if let Some(pkg) = self.scopes[scope.0].package.clone()
            && let Some(symbols) = self.packages.get_mut(&pkg)
        {
            symbols.interfaces.insert(i.name.clone(), info);
        }
        // Initializer blocks walk in the enclosing scope.
        for m in &i.members {
            if let InterfaceMember::Init(stmts) = m {
                self.collect_block(file, scope, stmts);
            }
        }
    }

    /// `namespace` definitions: bind plus table entry.
    fn collect_namespace(
        &mut self,
        file: usize,
        scope: ScopeId,
        stmt: &Stmt,
        name: &str,
        name_span: Option<Span>,
        value: Option<&Expr>,
    ) {
        let target = self.hoist_scope(scope);
        let name_span = name_span.unwrap_or_else(|| stmt_span(stmt));
        self.check_dup_namespace_def(file, target, name, name_span);
        self.bind(target, name, BindingKind::Namespace, name_span);
        // Record the namespace URI for source trait matching: a
        // literal string value, else the qualified-name default
        // (`package:name`, or the bare name in the default package).
        {
            let mut pkg_scope = scope;
            let package = loop {
                if let Some(pkg) = self.scopes[pkg_scope.0].package.clone() {
                    break pkg;
                }
                match self.scopes[pkg_scope.0].parent {
                    Some(parent) => pkg_scope = parent,
                    None => break String::new(),
                }
            };
            let uri = match value.map(|v| &super::coerce_infer::unwrapped(v).kind) {
                Some(ExprKind::Str(text)) => Some(text.clone()),
                Some(_) => None,
                None => Some(if package.is_empty() {
                    name.to_string()
                } else {
                    format!("{package}:{name}")
                }),
            };
            if let Some(uri) = uri {
                self.namespace_uris
                    .insert((package.clone(), name.to_string()), uri.clone());
                if self.namespace_uris_by_file.len() <= file {
                    self.namespace_uris_by_file
                        .resize_with(file + 1, HashMap::new);
                }
                self.namespace_uris_by_file[file].insert((package, name.to_string()), uri);
            }
        }
        if let Some(pkg) = self.scopes[scope.0].package.clone()
            && let Some(symbols) = self.packages.get_mut(&pkg)
        {
            symbols.namespaces.insert(
                name.to_owned(),
                ItemInfo {
                    fqname: qualify(Some(&pkg), name),
                    file,
                    base: None,
                    interfaces: Vec::new(),
                    bases: Vec::new(),
                    members: HashMap::new(),
                    member_details: Vec::new(),
                    is_namespace: true,
                    is_dynamic: false,
                    is_final: false,
                    span: stmt_span(stmt),
                },
            );
        }
        if let Some(v) = value {
            self.collect_expr(file, scope, v);
        }
    }

    #[allow(
        clippy::too_many_lines,
        reason = "one match arm per statement shape mirroring the reference AST walk"
    )]
    pub(crate) fn collect_stmt(&mut self, file: usize, scope: ScopeId, stmt: &Stmt) {
        match stmt {
            Stmt::Block(stmts) => self.collect_block(file, scope, stmts),
            Stmt::Empty
            | Stmt::Break { .. }
            | Stmt::Continue { .. }
            | Stmt::Include(_)
            | Stmt::UsePragma(_)
            | Stmt::BinaryDef(_)
            | Stmt::Error(_) => {}
            Stmt::Expr(e) | Stmt::Throw(e) | Stmt::DefaultXmlNamespace(e) => {
                self.collect_expr(file, scope, e);
            }
            Stmt::Var(v) => self.collect_var(file, scope, v, false),
            Stmt::Function(f) => self.collect_function(file, scope, f),
            Stmt::Class(c) => self.collect_class(file, scope, c),
            Stmt::Interface(i) => self.collect_interface(file, scope, i),
            Stmt::If {
                cond,
                then_branch,
                else_branch,
            } => self.collect_if(file, scope, cond, then_branch, else_branch.as_deref()),
            Stmt::While { cond, body } => {
                self.check_assign_in_cond(file, scope, cond);
                self.collect_expr(file, scope, cond);
                self.collect_stmt(file, scope, body);
            }
            Stmt::DoWhile { body, cond } => {
                self.collect_stmt(file, scope, body);
                self.check_assign_in_cond(file, scope, cond);
                self.collect_expr(file, scope, cond);
            }
            Stmt::For {
                init,
                cond,
                step,
                body,
            } => self.collect_for(
                file,
                scope,
                init.as_ref(),
                cond.as_ref(),
                step.as_ref(),
                body,
            ),
            Stmt::ForIn {
                binding,
                target,
                body,
                ..
            } => self.collect_for_in(file, scope, binding, target, body),
            Stmt::Switch { scrutinee, cases } => {
                self.collect_expr(file, scope, scrutinee);
                for c in cases {
                    if let Some(v) = &c.value {
                        self.collect_expr(file, scope, v);
                    }
                    self.collect_block(file, scope, &c.body);
                }
            }
            Stmt::Try {
                body,
                catches,
                finally,
            } => {
                self.collect_try(file, scope, body, catches, finally.as_deref());
            }
            Stmt::Return { expr: e, .. } => {
                if let Some(e) = e {
                    self.collect_expr(file, scope, e);
                    self.check_return_value(file, e);
                }
            }
            Stmt::Labeled { body, .. } => self.collect_stmt(file, scope, body),
            Stmt::Import(import) => self.collect_import(file, scope, import),
            Stmt::UseNamespace { name, span } => {
                self.uses.push(Use {
                    path: name.clone(),
                    span: *span,
                    scope,
                    kind: UseKind::UseDirective,
                    receiver: None,
                    file,
                });
            }
            Stmt::SuperCall { args, .. } => {
                for a in args {
                    self.collect_expr(file, scope, a);
                }
            }
            Stmt::With { target, body } => {
                self.collect_expr(file, scope, target);
                let with_scope = self.push_scope(ScopeKind::With, scope, None);
                self.collect_stmt(file, with_scope, body);
            }
            Stmt::NamespaceDef {
                name,
                name_span,
                value,
                ..
            } => {
                self.collect_namespace(file, scope, stmt, name, *name_span, value.as_ref());
            }
        }
    }
}
