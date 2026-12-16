//! Class and interface member walking for compile-surface
//! collection: member signatures, field bindings, initializer
//! blocks, and duplicate-definition frame tracking (see
//! `conflict`), split out of `walk` for file size.

use std::collections::{HashMap, HashSet};

use asc_frontend::ast::{ClassDef, InterfaceDef, InterfaceMember, Stmt};

use crate::sigrefs::{push_definition, sig_refs, type_refs};
use crate::surface::{ClassInfo, NewCtx, RefKind, RefStage, Surface, class_info};

pub(crate) fn visit_class(
    src: &str,
    pkg: &str,
    imports: &[String],
    def: &ClassDef,
    surface: &mut Surface,
) {
    push_definition(surface, pkg, &def.name, &def.attrs);
    if !pkg.is_empty() && !crate::lint::has_access(&def.attrs) {
        crate::lint::namespace_warning(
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
    let mut frame = crate::conflict::MemberFrame::default();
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
    if !pkg.is_empty() && !crate::lint::has_access(&def.attrs) {
        crate::lint::namespace_warning(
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
    let mut frame = crate::conflict::MemberFrame::default();
    for member in &def.members {
        match member {
            InterfaceMember::Method {
                attrs,
                name,
                name_span,
                sig,
                ..
            } => {
                if let Some(name) = name {
                    let kind = if attrs.iter().any(|a| a == "get") {
                        crate::conflict::MemberFnKind::Getter
                    } else if attrs.iter().any(|a| a == "set") {
                        crate::conflict::MemberFnKind::Setter
                    } else {
                        crate::conflict::MemberFnKind::Method
                    };
                    frame.function_member(
                        surface,
                        kind,
                        name,
                        name_span.map_or(0, |s| s.offset),
                        crate::conflict::is_static(attrs),
                        None,
                        sig.return_type.is_some(),
                    );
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
                    if let Stmt::Var(var) = stmt {
                        for binding in &var.bindings {
                            crate::conflict::conflict_ref(
                                surface,
                                binding.span.offset,
                                crate::conflict::VAR_IN_INTERFACE_MSG.to_string(),
                            );
                            frame.var_binding(
                                surface,
                                &binding.name,
                                binding.span.offset,
                                crate::conflict::is_static(&var.attrs),
                                None,
                            );
                        }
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
    frame: &mut crate::conflict::MemberFrame,
    surface: &mut Surface,
) {
    let class_leaf = class.map(|c| c.owner.rsplit('.').next().unwrap_or(&c.owner).to_string());
    match stmt {
        Stmt::Function(fun) => {
            if let Some(name) = &fun.name {
                let kind = if fun.is_getter {
                    crate::conflict::MemberFnKind::Getter
                } else if fun.is_setter {
                    crate::conflict::MemberFnKind::Setter
                } else {
                    crate::conflict::MemberFnKind::Method
                };
                frame.function_member(
                    surface,
                    kind,
                    name,
                    fun.name_span.map_or(fun.span.offset, |s| s.offset),
                    crate::conflict::is_static(&fun.attrs),
                    class_leaf.as_deref(),
                    fun.sig.return_type.is_some(),
                );
            }
            let fun_name = fun.name.as_deref().unwrap_or("anonymous");
            let is_ctor = crate::lint::is_constructor(fun_name, class);
            sig_refs(
                src, pkg, imports, &fun.sig, class, fun_name, is_ctor, surface,
            );
            if !crate::lint::has_access(&fun.attrs)
                && !is_ctor
                && let (Some(name), Some(owner)) = (&fun.name, class.map(|c| c.owner.clone()))
            {
                let leaf = owner.rsplit('.').next().unwrap_or(&owner);
                let ns = format!("{leaf}:");
                crate::lint::namespace_warning(
                    surface,
                    "function",
                    name,
                    fun.name_span.map_or(fun.span.offset, |s| s.offset),
                    &ns,
                );
            }
            let empty_locals: HashSet<String> = HashSet::new();
            let empty_types: HashMap<String, String> = HashMap::new();
            crate::body::walk_function_body(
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
        Stmt::Var(var) => {
            if !crate::lint::has_access(&var.attrs)
                && let Some(owner) = class.map(|c| c.owner.clone())
            {
                let leaf = owner.rsplit('.').next().unwrap_or(&owner);
                let ns = format!("{leaf}:");
                for binding in &var.bindings {
                    crate::lint::namespace_warning(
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
                    crate::conflict::is_static(&var.attrs),
                    class_leaf.as_deref(),
                );
                visit_binding(src, pkg, imports, var.is_const, binding, class, surface);
            }
        }
        // Class initializer blocks (instance/static) are bodies in
        // the class scope (probed: checked once, body stage).
        Stmt::Block(stmts) => {
            crate::body::walk_initializer_block(src, pkg, imports, stmts, class, surface);
        }
        _ => {}
    }
}

#[allow(
    clippy::too_many_arguments,
    reason = "shared walk context (src/pkg/imports/class) threaded explicitly"
)]
pub(crate) fn visit_binding(
    src: &str,
    pkg: &str,
    imports: &[String],
    is_const: bool,
    binding: &asc_frontend::ast::VarBinding,
    class: Option<&ClassInfo>,
    surface: &mut Surface,
) {
    crate::lint::binding_warnings(surface, is_const, binding);
    let ty = binding.ty.as_ref();
    let init = binding.init.as_ref();
    if let Some(ty) = ty {
        type_refs(
            src,
            pkg,
            imports,
            ty,
            RefStage::Field,
            RefKind::Type,
            surface,
        );
    }
    if let Some(init) = init {
        let locals: HashSet<String> = HashSet::new();
        let local_types: HashMap<String, String> = HashMap::new();
        let scope = crate::news::ExprScope {
            locals: &locals,
            local_types: &local_types,
            class,
            suppress_values: false,
            rest_collided: None,
        };
        crate::news::collect_news(src, pkg, imports, init, NewCtx::FieldInit, &scope, surface);
    }
}
