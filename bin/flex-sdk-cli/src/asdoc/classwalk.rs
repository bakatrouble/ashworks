//! Class and interface member walking for compile-surface
//! collection: member signatures, field bindings, initializer
//! blocks, and duplicate-definition frame tracking (see
//! `conflict`), split out of `walk` for file size.
//!
//! FLEX-306: these are now inherent methods on
//! `walk::SurfaceWalker`, entered from its `Visit`
//! overrides (`visit_class_def`, `visit_interface_def`,
//! `visit_interface_member`, and the class-context arm of
//! `visit_stmt`). The per-class `ClassInfo`/`MemberFrame`
//! pair the hand walkers threaded by parameter lives on
//! the walker's `class_stack`.

use std::collections::{HashMap, HashSet};

use asc_frontend::ast::{ClassDef, FunctionDef, InterfaceDef, Stmt, StmtKind, VarDef};
use asc_frontend::visit::Visit;

use crate::asdoc::memberdecl::{DeclKind, MemberDecl};
use crate::asdoc::sigrefs::{push_definition, sig_refs, type_refs};
use crate::asdoc::surface::{RefKind, RefStage, class_info};
use crate::asdoc::walk::{ClassCtx, SurfaceWalker};

impl SurfaceWalker<'_> {
    pub(crate) fn class_entry(&mut self, def: &ClassDef) {
        push_definition(&mut self.surface, &self.pkg, &def.name, &def.attrs);
        if !self.pkg.is_empty() && !crate::asdoc::lint::has_access(&def.attrs) {
            crate::asdoc::lint::namespace_warning(
                &mut self.surface,
                "class",
                &def.name,
                def.name_span.map_or(def.span.offset, |s| s.offset),
                &self.pkg,
            );
        }
        if let Some(base) = &def.base {
            type_refs(
                self.src,
                &self.pkg,
                &self.imports,
                base,
                RefStage::Header,
                RefKind::BaseClass,
                &mut self.surface,
            );
        }
        for iface in &def.interfaces {
            type_refs(
                self.src,
                &self.pkg,
                &self.imports,
                iface,
                RefStage::Header,
                RefKind::Interface,
                &mut self.surface,
            );
        }
        let info = class_info(def, &self.pkg);
        self.class_stack.push(ClassCtx {
            owner: info.owner.clone(),
            info: Some(info),
            frame: crate::asdoc::conflict::MemberFrame::default(),
        });
        for member in &def.members {
            self.visit_stmt(member);
        }
        self.class_stack.pop();
    }

    pub(crate) fn interface_entry(&mut self, def: &InterfaceDef) {
        push_definition(&mut self.surface, &self.pkg, &def.name, &def.attrs);
        if !self.pkg.is_empty() && !crate::asdoc::lint::has_access(&def.attrs) {
            crate::asdoc::lint::namespace_warning(
                &mut self.surface,
                "class",
                &def.name,
                def.name_span.map_or(def.span.offset, |s| s.offset),
                &self.pkg,
            );
        }
        for base in &def.bases {
            type_refs(
                self.src,
                &self.pkg,
                &self.imports,
                base,
                RefStage::Header,
                RefKind::Interface,
                &mut self.surface,
            );
        }
        let owner = if self.pkg.is_empty() {
            def.name.to_string()
        } else {
            format!("{}.{}", self.pkg, def.name)
        };
        self.class_stack.push(ClassCtx {
            info: None,
            owner,
            frame: crate::asdoc::conflict::MemberFrame::default(),
        });
        for member in &def.members {
            self.visit_interface_member(member);
        }
        self.class_stack.pop();
    }

    pub(crate) fn member_stmt(&mut self, stmt: &Stmt) {
        match &stmt.kind {
            StmtKind::Function(fun) => {
                self.function_member_entry(fun);
            }
            StmtKind::Var(var) => {
                self.var_member_entry(var);
            }
            // Class initializer blocks (instance/static) are bodies in
            // the class scope (probed: checked once, body stage).
            StmtKind::Block(stmts) => {
                let class = self
                    .class_stack
                    .last()
                    .unwrap_or_else(|| unreachable!("member outside class"))
                    .info
                    .as_ref();
                crate::asdoc::body::walk_initializer_block(
                    self.src,
                    &self.pkg,
                    &self.imports,
                    stmts,
                    class,
                    &mut self.surface,
                );
            }
            _ => {}
        }
    }

    fn function_member_entry(&mut self, fun: &FunctionDef) {
        let ctx = self
            .class_stack
            .last_mut()
            .unwrap_or_else(|| unreachable!("function member outside class"));
        let info = ctx.info.as_ref();
        let class_leaf = info.map(|c| c.owner.rsplit('.').next().unwrap_or(&c.owner));
        if let Some(name) = &fun.name {
            let kind = if fun.is_getter {
                crate::asdoc::conflict::MemberFnKind::Getter
            } else if fun.is_setter {
                crate::asdoc::conflict::MemberFnKind::Setter
            } else {
                crate::asdoc::conflict::MemberFnKind::Method
            };
            ctx.frame.function_member(
                &mut self.surface,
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
            if !is_ctor_shape && let Some(class) = info {
                self.surface.member_decls.push(MemberDecl {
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
        let is_ctor = crate::asdoc::lint::is_constructor(fun_name, info);
        sig_refs(
            self.src,
            &self.pkg,
            &self.imports,
            &fun.sig,
            info,
            fun_name,
            is_ctor,
            &mut self.surface,
        );
        if !crate::asdoc::lint::has_access(&fun.attrs)
            && !is_ctor
            && let (Some(name), Some(owner)) = (&fun.name, info.map(|c| c.owner.clone()))
        {
            let leaf = owner.rsplit('.').next().unwrap_or(&owner);
            let ns = format!("{leaf}:");
            crate::asdoc::lint::namespace_warning(
                &mut self.surface,
                "function",
                name,
                fun.name_span.map_or(fun.span.offset, |s| s.offset),
                &ns,
            );
        }
        let empty_locals: HashSet<String> = HashSet::new();
        let empty_types: HashMap<String, String> = HashMap::new();
        crate::asdoc::body::walk_function_body(
            self.src,
            &self.pkg,
            &self.imports,
            fun,
            info,
            &empty_locals,
            &empty_types,
            &HashSet::new(),
            &mut self.surface,
        );
    }

    fn var_member_entry(&mut self, var: &VarDef) {
        let ctx = self
            .class_stack
            .last_mut()
            .unwrap_or_else(|| unreachable!("var member outside class"));
        let info = ctx.info.as_ref();
        let class_leaf = info.map(|c| c.owner.rsplit('.').next().unwrap_or(&c.owner));
        if !crate::asdoc::lint::has_access(&var.attrs)
            && let Some(owner) = info.map(|c| c.owner.clone())
        {
            let leaf = owner.rsplit('.').next().unwrap_or(&owner);
            let ns = format!("{leaf}:");
            for binding in &var.bindings {
                crate::asdoc::lint::namespace_warning(
                    &mut self.surface,
                    "var",
                    &binding.name,
                    binding.span.offset,
                    &ns,
                );
            }
        }
        for binding in &var.bindings {
            ctx.frame.var_binding(
                &mut self.surface,
                &binding.name,
                binding.span.offset,
                crate::asdoc::conflict::is_static(&var.attrs),
                class_leaf,
            );
            if let Some(class) = info {
                self.surface.member_decls.push(MemberDecl {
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
                self.src,
                &self.pkg,
                &self.imports,
                var.is_const,
                binding,
                info,
                &mut self.surface,
                true,
            );
        }
    }
}
