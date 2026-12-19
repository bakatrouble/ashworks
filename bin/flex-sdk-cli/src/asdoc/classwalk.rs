//! Class and interface member walking for compile-surface
//! collection: member signatures, field bindings, initializer
//! blocks, and duplicate-definition frame tracking (see
//! `conflict`), split out of `walk` for file size.

use std::collections::{HashMap, HashSet};

use asc_frontend::ast::{
    ClassDef, FunctionDef, InterfaceDef, InterfaceMember, Stmt, StmtKind, VarDef,
};

use crate::asdoc::memberdecl::{DeclKind, MemberDecl};
use crate::asdoc::sigrefs::{push_definition, sig_refs, type_refs};
use crate::asdoc::surface::{ClassInfo, RefKind, RefStage, Surface, class_info};

pub(crate) fn visit_class(
    src: &str,
    pkg: &str,
    imports: &[String],
    def: &ClassDef,
    surface: &mut Surface,
) {
    push_definition(surface, pkg, &def.name, &def.attrs);
    if !pkg.is_empty() && !crate::asdoc::lint::has_access(&def.attrs) {
        crate::asdoc::lint::namespace_warning(
            surface,
            "class",
            &def.name,
            def.name_span.map_or(def.span.offset, |s| s.offset),
            pkg,
        );
    }
    if let Some(base) = &def.base {
        type_refs(
            src,
            pkg,
            imports,
            base,
            RefStage::Header,
            RefKind::BaseClass,
            surface,
        );
    }
    for iface in &def.interfaces {
        type_refs(
            src,
            pkg,
            imports,
            iface,
            RefStage::Header,
            RefKind::Interface,
            surface,
        );
    }
    let info = class_info(def, pkg);
    let mut frame = crate::asdoc::conflict::MemberFrame::default();
    for member in &def.members {
        visit_member(src, pkg, imports, member, Some(&info), &mut frame, surface);
    }
}

pub(crate) fn visit_interface(
    src: &str,
    pkg: &str,
    imports: &[String],
    def: &InterfaceDef,
    surface: &mut Surface,
) {
    push_definition(surface, pkg, &def.name, &def.attrs);
    if !pkg.is_empty() && !crate::asdoc::lint::has_access(&def.attrs) {
        crate::asdoc::lint::namespace_warning(
            surface,
            "class",
            &def.name,
            def.name_span.map_or(def.span.offset, |s| s.offset),
            pkg,
        );
    }
    for base in &def.bases {
        type_refs(
            src,
            pkg,
            imports,
            base,
            RefStage::Header,
            RefKind::Interface,
            surface,
        );
    }
    let mut frame = crate::asdoc::conflict::MemberFrame::default();
    let owner = if pkg.is_empty() {
        def.name.to_string()
    } else {
        format!("{pkg}.{}", def.name)
    };
    for member in &def.members {
        visit_interface_member(src, pkg, imports, member, &owner, &mut frame, surface);
    }
}

#[allow(
    clippy::too_many_arguments,
    reason = "shared walk context (src/pkg/imports/owner) threaded explicitly"
)]
fn visit_interface_member(
    src: &str,
    pkg: &str,
    imports: &[String],
    member: &InterfaceMember,
    owner: &str,
    frame: &mut crate::asdoc::conflict::MemberFrame,
    surface: &mut Surface,
) {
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
                frame.function_member(
                    surface,
                    kind,
                    name,
                    name_span.map_or(0, |s| s.offset),
                    crate::asdoc::conflict::is_static(attrs),
                    None,
                    sig.return_type.is_some(),
                );
                surface.member_decls.push(MemberDecl {
                    owner: owner.to_string(),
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
                src,
                pkg,
                imports,
                sig,
                None,
                name.as_deref().unwrap_or("anonymous"),
                false,
                surface,
            );
        }
        InterfaceMember::Init(stmts) => {
            for stmt in stmts {
                if let StmtKind::Var(var) = &stmt.kind {
                    for binding in &var.bindings {
                        crate::asdoc::conflict::conflict_ref(
                            surface,
                            binding.span.offset,
                            crate::asdoc::conflict::VAR_IN_INTERFACE_MSG.to_string(),
                        );
                        frame.var_binding(
                            surface,
                            &binding.name,
                            binding.span.offset,
                            crate::asdoc::conflict::is_static(&var.attrs),
                            None,
                        );
                        surface.member_decls.push(MemberDecl {
                            owner: owner.to_string(),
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
    }
}

#[allow(
    clippy::too_many_arguments,
    reason = "shared walk context (src/pkg/imports/class) threaded explicitly"
)]
fn visit_member(
    src: &str,
    pkg: &str,
    imports: &[String],
    stmt: &Stmt,
    class: Option<&ClassInfo>,
    frame: &mut crate::asdoc::conflict::MemberFrame,
    surface: &mut Surface,
) {
    let class_leaf = class.map(|c| c.owner.rsplit('.').next().unwrap_or(&c.owner));
    match &stmt.kind {
        StmtKind::Function(fun) => {
            visit_function_stmt(src, pkg, imports, fun, class, class_leaf, frame, surface);
        }
        StmtKind::Var(var) => {
            visit_var_stmt(src, pkg, imports, var, class, class_leaf, frame, surface);
        }
        // Class initializer blocks (instance/static) are bodies in
        // the class scope (probed: checked once, body stage).
        StmtKind::Block(stmts) => {
            crate::asdoc::body::walk_initializer_block(src, pkg, imports, stmts, class, surface);
        }
        _ => {}
    }
}

#[allow(
    clippy::too_many_arguments,
    reason = "shared walk context (src/pkg/imports/class) threaded explicitly"
)]
fn visit_function_stmt(
    src: &str,
    pkg: &str,
    imports: &[String],
    fun: &FunctionDef,
    class: Option<&ClassInfo>,
    class_leaf: Option<&str>,
    frame: &mut crate::asdoc::conflict::MemberFrame,
    surface: &mut Surface,
) {
    if let Some(name) = &fun.name {
        let kind = if fun.is_getter {
            crate::asdoc::conflict::MemberFnKind::Getter
        } else if fun.is_setter {
            crate::asdoc::conflict::MemberFnKind::Setter
        } else {
            crate::asdoc::conflict::MemberFnKind::Method
        };
        frame.function_member(
            surface,
            kind,
            name,
            fun.name_span.map_or(fun.span.offset, |s| s.offset),
            crate::asdoc::conflict::is_static(&fun.attrs),
            class_leaf,
            fun.sig.return_type.is_some(),
        );
        let is_ctor_shape = kind == crate::asdoc::conflict::MemberFnKind::Method
            && !crate::asdoc::conflict::is_static(&fun.attrs)
            && class_leaf == Some(name.as_str());
        if !is_ctor_shape && let Some(class) = class {
            surface.member_decls.push(MemberDecl {
                owner: class.owner.clone(),
                owner_is_interface: false,
                name: name.to_string(),
                kind: match kind {
                    crate::asdoc::conflict::MemberFnKind::Method => DeclKind::Method,
                    crate::asdoc::conflict::MemberFnKind::Getter => DeclKind::Getter,
                    crate::asdoc::conflict::MemberFnKind::Setter => DeclKind::Setter,
                },
                is_static: crate::asdoc::conflict::is_static(&fun.attrs),
                is_override: fun
                    .attrs
                    .has_modifier(asc_frontend::ast::Modifiers::OVERRIDE),
                offset: fun.name_span.map_or(fun.span.offset, |s| s.offset),
                attrs_offset: fun.span.offset,
                access: crate::asdoc::conflict::decl_access(&fun.attrs),
            });
        }
    }
    let fun_name = fun.name.as_deref().unwrap_or("anonymous");
    let is_ctor = crate::asdoc::lint::is_constructor(fun_name, class);
    sig_refs(
        src, pkg, imports, &fun.sig, class, fun_name, is_ctor, surface,
    );
    if !crate::asdoc::lint::has_access(&fun.attrs)
        && !is_ctor
        && let (Some(name), Some(owner)) = (&fun.name, class.map(|c| c.owner.clone()))
    {
        let leaf = owner.rsplit('.').next().unwrap_or(&owner);
        let ns = format!("{leaf}:");
        crate::asdoc::lint::namespace_warning(
            surface,
            "function",
            name,
            fun.name_span.map_or(fun.span.offset, |s| s.offset),
            &ns,
        );
    }
    let empty_locals: HashSet<String> = HashSet::new();
    let empty_types: HashMap<String, String> = HashMap::new();
    crate::asdoc::body::walk_function_body(
        src,
        pkg,
        imports,
        fun,
        class,
        &empty_locals,
        &empty_types,
        &HashSet::new(),
        surface,
    );
}

#[allow(
    clippy::too_many_arguments,
    reason = "shared walk context (src/pkg/imports/class) threaded explicitly"
)]
fn visit_var_stmt(
    src: &str,
    pkg: &str,
    imports: &[String],
    var: &VarDef,
    class: Option<&ClassInfo>,
    class_leaf: Option<&str>,
    frame: &mut crate::asdoc::conflict::MemberFrame,
    surface: &mut Surface,
) {
    if !crate::asdoc::lint::has_access(&var.attrs)
        && let Some(owner) = class.map(|c| c.owner.clone())
    {
        let leaf = owner.rsplit('.').next().unwrap_or(&owner);
        let ns = format!("{leaf}:");
        for binding in &var.bindings {
            crate::asdoc::lint::namespace_warning(
                surface,
                "var",
                &binding.name,
                binding.span.offset,
                &ns,
            );
        }
    }
    for binding in &var.bindings {
        frame.var_binding(
            surface,
            &binding.name,
            binding.span.offset,
            crate::asdoc::conflict::is_static(&var.attrs),
            class_leaf,
        );
        if let Some(class) = class {
            surface.member_decls.push(MemberDecl {
                owner: class.owner.clone(),
                owner_is_interface: false,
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
                access: crate::asdoc::conflict::decl_access(&var.attrs),
            });
        }
        crate::asdoc::fielddefault::visit_binding(
            src,
            pkg,
            imports,
            var.is_const,
            binding,
            class,
            surface,
            true,
        );
    }
}
