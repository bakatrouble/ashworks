//! Semantics: collection: interface declarations and member
//! signatures (interface-namespace traits,
//! `FlowAnalyzer.java:6337-6356`).

use super::core::{Resolver, UseKind};
use super::symbols::{BindingKind, ItemInfo, ScopeId};
use super::util::qualify;
use asc_parser::ast::{InterfaceDef, InterfaceMember};
use std::collections::HashMap;

impl Resolver {
    /// Interface declarations and member signatures.
    pub(crate) fn collect_interface(&mut self, file: usize, scope: ScopeId, i: &InterfaceDef) {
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
                .map(asc_parser::ast::TypeExpression::qualified)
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
                        is_final: false,
                        is_data: false,
                        param_types: super::inherit_provider::sig_param_types(&sig.params),
                        value_type: sig
                            .return_type
                            .as_ref()
                            .map(asc_parser::ast::TypeExpression::qualified),
                        init_null: false,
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
}
