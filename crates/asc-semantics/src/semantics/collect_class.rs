//! Semantics: collection: class declarations (split from
//! `collect_decl.rs` for the line cap; visitor port).
use super::collect_visit::CollectVisitor;
use super::core::{ClassCtx, Use, UseKind};
use super::inherit_provider::{ClassFuncBinding, ClassNodeRec, ClassVarBinding, ClassVarRec};
use super::member_details::member_details_of;
use super::symbols::{BindingKind, ItemInfo, ScopeKind};
use super::util::{accessor_name, qualify};
use crate::typed::MemberDetail;
use ash_asc_parser::ast::{ClassDef, StmtKind};
use std::collections::HashMap;

impl CollectVisitor<'_> {
    #[expect(
        clippy::too_many_lines,
        clippy::cognitive_complexity,
        reason = "single-pass class collection mirroring the reference scope walk; member-loop branches share the collected bindings"
    )]
    pub(crate) fn collect_class(&mut self, c: &ClassDef) {
        let file = self.file;
        let scope = self.scope;
        let target = self.resolver.hoist_scope(scope);
        self.resolver.warn_missing_namespace_decl(
            file,
            target,
            "class",
            &c.name,
            &c.attrs,
            c.name_span.unwrap_or(c.span),
        );
        self.resolver
            .check_dup_class(file, target, &c.name, c.name_span.unwrap_or(c.span));
        self.resolver.bind(
            target,
            &c.name,
            BindingKind::Class,
            c.name_span.unwrap_or(c.span),
        );
        self.collect_event_metadata(c);
        self.resolver.enclosing.push(ClassCtx { name: c.name });
        if let Some(base) = &c.base {
            self.resolver.collect_type(file, scope, base, UseKind::Base);
        }
        for i in &c.interfaces {
            self.resolver.collect_type(file, scope, i, UseKind::Base);
        }
        let class_scope = self
            .resolver
            .push_scope(ScopeKind::Class, scope, None, file);
        self.resolver.scopes[class_scope.0].class_name = Some(c.name.to_string());
        let package = self.resolver.scopes[scope.0]
            .package
            .clone()
            .unwrap_or_default();
        let colon_qname = if package.is_empty() {
            c.name.to_string()
        } else {
            format!("{package}:{}", c.name)
        };
        let mut member_details: Vec<MemberDetail> = Vec::new();
        let mut own_members: Vec<(u32, MemberDetail)> = Vec::new();
        let mut class_var_bindings: Vec<ClassVarBinding> = Vec::new();
        let mut class_func_bindings: Vec<ClassFuncBinding> = Vec::new();
        // Member names first (so method bodies see later fields).
        // Namespace URIs snapshot for this file (record-time
        // user-namespace normalization).
        let file_uris = self
            .resolver
            .namespace_uris_by_file
            .get(file)
            .cloned()
            .unwrap_or_default();
        let file_imports = self
            .resolver
            .explicit_imports_by_file
            .get(file)
            .cloned()
            .unwrap_or_default();
        for (index, m) in c.members.iter().enumerate() {
            let index = u32::try_from(index).unwrap_or(u32::MAX);
            for detail in member_details_of(m, &package, &colon_qname, &file_uris, &file_imports) {
                own_members.push((index, detail.clone()));
                member_details.push(detail);
            }
            if let StmtKind::Var(v) = &m.kind {
                for b in &v.bindings {
                    class_var_bindings.push(ClassVarBinding {
                        name: b.name.to_string(),
                        node: b.id,
                        stmt: v.id,
                        span: b.span,
                        attrs: v.attrs.clone(),
                        is_static: v.attrs.has_modifier(ash_asc_parser::ast::Modifiers::STATIC),
                        index,
                    });
                }
            }
            if let StmtKind::Function(f) = &m.kind
                && let Some(name) = accessor_name(f)
            {
                let name_span = f.name_span.unwrap_or(f.span);
                // Accessor-pair span (`ConstantEvaluator.java:2709-2711`):
                // getter result type / setter parameter type, else the
                // signature position (`no_return_span`).
                let pair_span = if f.is_getter {
                    f.sig
                        .return_type
                        .as_ref()
                        .map_or_else(|| f.sig.no_return_span.unwrap_or(name_span), |t| t.span)
                } else if f.is_setter {
                    f.sig
                        .params
                        .first()
                        .and_then(|p| p.ty.as_ref())
                        .map_or_else(|| f.sig.no_return_span.unwrap_or(name_span), |t| t.span)
                } else {
                    name_span
                };
                class_func_bindings.push(ClassFuncBinding {
                    is_ctor: name == c.name,
                    name,
                    node: f.id,
                    span: name_span,
                    attrs: f.attrs.clone(),
                    is_getter: f.is_getter,
                    is_setter: f.is_setter,
                    is_static: f.attrs.has_modifier(ash_asc_parser::ast::Modifiers::STATIC),
                    index,
                    param_types: super::inherit_provider::sig_param_types(&f.sig.params),
                    value_type: f
                        .sig
                        .return_type
                        .as_ref()
                        .map(ash_asc_parser::ast::TypeRef::qualified),
                    pair_span,
                });
            }
            self.resolver.bind_class_member(file, class_scope, m);
        }
        if let Some(pkg) = self.resolver.scopes[scope.0].package.clone() {
            let mut members = HashMap::new();
            for m in &c.members {
                match &m.kind {
                    StmtKind::Var(v) => {
                        for b in &v.bindings {
                            members.insert(b.name.to_string(), v.span);
                        }
                    }
                    StmtKind::Function(f) => {
                        if let Some(name) = accessor_name(f) {
                            members.insert(name, f.span);
                        }
                    }
                    _ => {}
                }
            }
            let qualified_base = c
                .base
                .as_ref()
                .map(|b| self.resolver.qualify_via_import(scope, b));
            let qualified_interfaces: Vec<_> = c
                .interfaces
                .iter()
                .map(|i| self.resolver.qualify_via_import(scope, i))
                .collect();
            if let Some(symbols) = self.resolver.packages.get_mut(&pkg) {
                symbols.classes.insert(
                    c.name.to_string(),
                    ItemInfo {
                        fqname: qualify(Some(&pkg), &c.name),
                        file,
                        base: qualified_base,
                        interfaces: qualified_interfaces,
                        bases: Vec::new(),
                        members,
                        member_details: member_details.clone(),
                        is_namespace: false,
                        is_dynamic: c
                            .attrs
                            .has_modifier(ash_asc_parser::ast::Modifiers::DYNAMIC),
                        is_final: c.attrs.has_modifier(ash_asc_parser::ast::Modifiers::FINAL),
                        span: c.span,
                        node: c.id,
                    },
                );
            }
        }
        self.resolver.class_nodes.push(ClassNodeRec {
            file,
            node: c.id,
            span: c.span,
            name: c.name.to_string(),
            package: package.clone(),
            is_interface: false,
            is_dynamic: c
                .attrs
                .has_modifier(ash_asc_parser::ast::Modifiers::DYNAMIC),
            base: c.base.clone(),
            bases: Vec::new(),
            member_details: member_details.clone(),
        });
        self.resolver.class_vars.push(ClassVarRec {
            file,
            name: c.name.to_string(),
            package: package.clone(),
            base: c
                .base
                .as_ref()
                .map(|b| self.resolver.resolve_qname(scope, b)),
            base_span: c.base.as_ref().map(|b| b.span),
            is_final: c.attrs.has_modifier(ash_asc_parser::ast::Modifiers::FINAL),
            interfaces: c
                .interfaces
                .iter()
                .map(|i| self.resolver.resolve_qname(scope, i))
                .collect(),
            vars: class_var_bindings,
            funcs: class_func_bindings,
            own_members,
        });
        // Bodies. Definition members collect in the class scope;
        // bare statements directly in the class body (expression
        // statements, blocks, control flow) collect in the
        // enclosing scope: the reference evaluates them outside
        // the instance frame, so class members are invisible there
        // (`FlowAnalyzer` class-definition element evaluation;
        // reference-verified for Script top-level statements and
        // plain-AS class-body statements alike).
        for m in &c.members {
            let saved_scope = self.scope;
            self.scope = match m.kind {
                StmtKind::Var(_)
                | StmtKind::Function(_)
                | StmtKind::Class(_)
                | StmtKind::Interface(_)
                | StmtKind::NamespaceDef { .. } => class_scope,
                _ => scope,
            };
            // Direct `import` members carry the class-body site into
            // the recorded import uses (facts); every other
            // member collects with `None` (save/restore so a nested
            // class inside a member sees only its own imports marked).
            let saved_class_body = self.class_body.take();
            if matches!(m.kind, StmtKind::Import(_)) {
                self.class_body = Some(qualify(Some(&package), &c.name));
            }
            self.collect_stmt(m);
            self.class_body = saved_class_body;
            self.scope = saved_scope;
        }
        self.resolver.enclosing.pop();
        // Getter/setter type agreement (reference `kError_AccessorTypesMustMatch`).
        self.resolver.check_class_accessors(file, &c.members);
    }

    /// Class-level `[Event(type="...")]` deps (extracted from
    /// `collect_class` for complexity).
    fn collect_event_metadata(&mut self, c: &ClassDef) {
        let file = self.file;
        let scope = self.scope;
        self.resolver
            .collect_def_namespaces(file, scope, &c.attrs, c.span);
        // Java `SyntaxTreeEvaluator.processEventMetaData`
        // (SyntaxTreeEvaluator.java:488-495): a class-level
        // `[Event(type="…")]` adds `NameFormatter.toMultiName(type)`
        // to `unit.expressions`; bare types stay MultiNames that
        // `CULinkable` drops, qualified types are QName edges.
        for meta in &c.metadata {
            if meta.id != "Event" {
                continue;
            }
            if let Some(item) = meta
                .items
                .iter()
                .find(|item| item.key.as_deref() == Some("type"))
                && (item.value.contains('.') || item.value.contains(':'))
            {
                self.resolver.uses.push(Use {
                    path: item.value.clone(),
                    span: meta.span,
                    scope,
                    kind: UseKind::QualifiedLoad,
                    receiver: None,
                    node: None,
                    file,
                });
            }
        }
    }
}
