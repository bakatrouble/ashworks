//! Semantics: collection: class-member name binding (first pass
//! so method bodies see later fields).

use super::core::Resolver;
use super::symbols::{BindingKind, ScopeId};
use super::util::accessor_name;
use ash_asc_parser::ast::{Stmt, StmtKind};

impl Resolver {
    pub(crate) fn bind_class_member(&mut self, file: usize, class_scope: ScopeId, m: &Stmt) {
        match &m.kind {
            StmtKind::Var(v) => {
                let is_static = v.attrs.has_modifier(ash_asc_parser::ast::Modifiers::STATIC);
                for b in &v.bindings {
                    self.check_conflict_var(file, class_scope, b.name, b.span, is_static);
                    let kind = if v.is_const {
                        BindingKind::Const
                    } else {
                        BindingKind::Var
                    };
                    self.bind_node_kind(class_scope, &b.name, kind, b.span, b.id, is_static);
                }
            }
            StmtKind::Function(f) => {
                if let Some(name) = accessor_name(f) {
                    let is_static = f.attrs.has_modifier(ash_asc_parser::ast::Modifiers::STATIC);
                    self.bind_node_kind(
                        class_scope,
                        &name,
                        BindingKind::Function,
                        f.name_span.unwrap_or(f.span),
                        f.id,
                        is_static,
                    );
                }
            }
            StmtKind::Class(nested) => {
                self.bind(
                    class_scope,
                    &nested.name,
                    BindingKind::Class,
                    nested.name_span.unwrap_or(nested.span),
                );
            }
            StmtKind::Interface(nested) => {
                self.bind(
                    class_scope,
                    &nested.name,
                    BindingKind::Interface,
                    nested.name_span.unwrap_or(nested.span),
                );
            }
            StmtKind::NamespaceDef {
                name,
                name_span,
                span,
                ..
            } => {
                self.bind(
                    class_scope,
                    name,
                    BindingKind::Namespace,
                    name_span.unwrap_or(*span),
                );
            }
            _ => {}
        }
    }
}
