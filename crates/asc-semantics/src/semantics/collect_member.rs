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
                for b in &v.bindings {
                    self.check_conflict_var(file, class_scope, b.name, b.span);
                    let kind = if v.is_const {
                        BindingKind::Const
                    } else {
                        BindingKind::Var
                    };
                    self.bind_node(class_scope, &b.name, kind, b.span, b.id);
                }
            }
            StmtKind::Function(f) => {
                if let Some(name) = accessor_name(f) {
                    self.bind(
                        class_scope,
                        &name,
                        BindingKind::Function,
                        f.name_span.unwrap_or(f.span),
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
