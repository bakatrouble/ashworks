//! Semantics: collection: interface declarations and member
//! signatures (interface-namespace traits,
//! `FlowAnalyzer.java:6337-6356`).

use super::collect_visit::CollectVisitor;
use super::core::UseKind;
use super::inherit_provider::ClassNodeRec;
use super::symbols::{BindingKind, ItemInfo};
use super::util::qualify;
use ash_asc_parser::ast::{InterfaceDef, InterfaceMember};
use std::collections::HashMap;

impl CollectVisitor<'_> {
    /// Interface declarations and member signatures.
    /// Interface declarations and member signatures.
    #[expect(
        clippy::too_many_lines,
        reason = "one collection pass over the interface declaration and its members"
    )]
    pub(crate) fn collect_interface(&mut self, i: &InterfaceDef) {
        let file = self.file;
        let scope = self.scope;
        let target = self.resolver.hoist_scope(scope);
        self.resolver
            .check_dup_interface(file, target, &i.name, i.name_span.unwrap_or(i.span));
        self.resolver.bind(
            target,
            &i.name,
            BindingKind::Interface,
            i.name_span.unwrap_or(i.span),
        );
        self.resolver
            .collect_def_namespaces(file, scope, &i.attrs, i.span);
        let mut info = ItemInfo {
            fqname: qualify(self.resolver.scopes[scope.0].package.as_deref(), &i.name),
            file,
            base: None,
            interfaces: Vec::new(),
            bases: i
                .bases
                .iter()
                .map(|b| self.resolver.qualify_via_import(scope, b))
                .collect(),
            members: HashMap::new(),
            member_details: Vec::new(),
            is_namespace: false,
            is_dynamic: false,
            is_final: false,
            span: i.span,
            node: i.id,
        };
        let iface_package = self.resolver.scopes[scope.0]
            .package
            .clone()
            .unwrap_or_default();
        let iface_colon = if iface_package.is_empty() {
            i.name.to_string()
        } else {
            format!("{iface_package}:{}", i.name)
        };
        for m in &i.members {
            if let InterfaceMember::Method {
                name,
                sig,
                attrs,
                is_getter,
                is_setter,
                ..
            } = m
            {
                self.resolver
                    .collect_def_namespaces(file, scope, attrs, i.span);
                if let Some(n) = name {
                    info.members.insert(n.to_string(), i.span);
                    // Interface traits live under the interface namespace
                    // (`FlowAnalyzer.java:6337-6356` scan): accessors by
                    // their `get`/`set` attribute markers.
                    info.member_details.push(crate::typed::MemberDetail {
                        name: n.to_string(),
                        namespaces: vec![crate::typed::NamespaceView {
                            kind: crate::typed::NsKind::Custom,
                            uri: iface_colon.clone(),
                        }],
                        has_get: !*is_setter,
                        has_set: *is_setter,
                        has_method: !*is_getter && !*is_setter,
                        is_static: false,
                        is_const: false,
                        is_final: false,
                        is_data: false,
                        param_types: super::inherit_provider::sig_param_types(&sig.params),
                        value_type: sig
                            .return_type
                            .as_ref()
                            .map(ash_asc_parser::ast::TypeRef::qualified),
                        init_null: false,
                        attr_words: attrs.words.iter().map(|w| w.as_str().to_string()).collect(),
                        is_class: false,
                    });
                }
                for p in &sig.params {
                    if p.ty.is_none() && !p.rest {
                        self.resolver.warn_missing_param_type(file, p.span, &p.name);
                    }
                    if let Some(ty) = &p.ty {
                        self.resolver.collect_type(file, scope, ty, UseKind::Type);
                    }
                }
                if let Some(ret) = &sig.return_type {
                    self.resolver.collect_type(file, scope, ret, UseKind::Type);
                } else if let (Some(n), Some(span)) = (name, sig.no_return_span) {
                    self.resolver.warn_missing_return_type(file, span, n);
                }
            }
        }
        for b in &i.bases {
            self.resolver.collect_type(file, scope, b, UseKind::Base);
        }
        self.record_interface_node(i, file, &iface_package, &info);
        if let Some(pkg) = self.resolver.scopes[scope.0].package.clone()
            && let Some(symbols) = self.resolver.packages.get_mut(&pkg)
        {
            symbols.interfaces.insert(i.name.to_string(), info);
        }
        // Initializer blocks walk in the enclosing scope.
        for m in &i.members {
            if let InterfaceMember::Init(stmts) = m {
                self.collect_block(stmts);
            }
        }
    }

    /// Record the interface definition for the typed class facts
    ///, including outside-`package` definitions the
    /// package tables skip.
    fn record_interface_node(
        &mut self,
        i: &InterfaceDef,
        file: usize,
        package: &str,
        info: &ItemInfo,
    ) {
        self.resolver.class_nodes.push(ClassNodeRec {
            file,
            node: i.id,
            span: i.span,
            name: i.name.to_string(),
            package: package.to_string(),
            is_interface: true,
            is_dynamic: false,
            base: None,
            bases: i.bases.clone(),
            member_details: info.member_details.clone(),
        });
    }
}
