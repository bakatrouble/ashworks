//! Interface member walking for compile-surface
//! collection (split out of `classwalk` for the 400-line
//! layout cap): interface method declarations and the
//! `Init` statement lists, entered from
//! `walk::SurfaceWalker`'s `visit_interface_member`.
//! FLEX-306: inherent methods on the walker; the frame and
//! owner come from the `class_stack` context the entry
//! pushed (see `walk`).

use asc_frontend::ast::{InterfaceMember, Stmt, StmtKind};

use crate::asdoc::memberdecl::{DeclKind, MemberDecl};
use crate::asdoc::sigrefs::sig_refs;
use crate::asdoc::walk::SurfaceWalker;

impl SurfaceWalker<'_> {
    pub(crate) fn interface_member_entry(&mut self, member: &InterfaceMember) {
        match member {
            InterfaceMember::Method {
                attrs,
                name,
                name_span,
                sig,
                ..
            } => {
                if let Some(name) = name {
                    let kind = if attrs.has_modifier(asc_frontend::ast::Modifiers::GET) {
                        crate::asdoc::conflict::MemberFnKind::Getter
                    } else if attrs.has_modifier(asc_frontend::ast::Modifiers::SET) {
                        crate::asdoc::conflict::MemberFnKind::Setter
                    } else {
                        crate::asdoc::conflict::MemberFnKind::Method
                    };
                    let owner = self
                        .class_stack
                        .last()
                        .unwrap_or_else(|| unreachable!("interface member outside interface"))
                        .owner
                        .clone();
                    self.class_stack
                        .last_mut()
                        .unwrap_or_else(|| unreachable!("interface member outside interface"))
                        .frame
                        .function_member(
                            &mut self.surface,
                            kind,
                            name,
                            name_span.map_or(0, |s| s.offset),
                            crate::asdoc::conflict::is_static(attrs),
                            None,
                            sig.return_type.is_some(),
                        );
                    self.surface.member_decls.push(MemberDecl {
                        owner,
                        owner_is_interface: true,
                        name: name.to_string(),
                        kind: match kind {
                            crate::asdoc::conflict::MemberFnKind::Method => DeclKind::Method,
                            crate::asdoc::conflict::MemberFnKind::Getter => DeclKind::Getter,
                            crate::asdoc::conflict::MemberFnKind::Setter => DeclKind::Setter,
                        },
                        is_static: crate::asdoc::conflict::is_static(attrs),
                        is_override: attrs.has_modifier(asc_frontend::ast::Modifiers::OVERRIDE),
                        offset: name_span.map_or(0, |s| s.offset),
                        attrs_offset: name_span.map_or(0, |s| s.offset),
                        access: crate::asdoc::memberdecl::DeclAccess::Public,
                    });
                }
                sig_refs(
                    self.src,
                    &self.pkg,
                    &self.imports,
                    sig,
                    None,
                    name.as_deref().unwrap_or("anonymous"),
                    false,
                    &mut self.surface,
                );
            }
            InterfaceMember::Init(stmts) => {
                for stmt in stmts {
                    self.interface_init_stmt(stmt);
                }
            }
        }
    }

    fn interface_init_stmt(&mut self, stmt: &Stmt) {
        if let StmtKind::Var(var) = &stmt.kind {
            for binding in &var.bindings {
                crate::asdoc::conflict::conflict_ref(
                    &mut self.surface,
                    binding.span.offset,
                    crate::asdoc::conflict::VAR_IN_INTERFACE_MSG.to_string(),
                );
                let owner = self
                    .class_stack
                    .last()
                    .unwrap_or_else(|| unreachable!("interface init outside interface"))
                    .owner
                    .clone();
                self.class_stack
                    .last_mut()
                    .unwrap_or_else(|| unreachable!("interface init outside interface"))
                    .frame
                    .var_binding(
                        &mut self.surface,
                        &binding.name,
                        binding.span.offset,
                        crate::asdoc::conflict::is_static(&var.attrs),
                        None,
                    );
                self.surface.member_decls.push(MemberDecl {
                    owner,
                    owner_is_interface: true,
                    name: binding.name.to_string(),
                    kind: if var.is_const {
                        DeclKind::Const
                    } else {
                        DeclKind::Var
                    },
                    is_static: crate::asdoc::conflict::is_static(&var.attrs),
                    is_override: false,
                    offset: binding.span.offset,
                    attrs_offset: var.span.offset,
                    access: crate::asdoc::memberdecl::DeclAccess::Public,
                });
            }
        }
    }
}
