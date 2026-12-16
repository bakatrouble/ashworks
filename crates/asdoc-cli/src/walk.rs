//! Program walking for compile-surface collection: packages,
//! classes and script-style statements (`analyze_surface`), and
//! MXML `<fx:Script>` programs (`analyze_script_surface`), split
//! out of `surface` (which owns the shared ref/stage types).

use std::collections::{HashMap, HashSet};

use asc_frontend::ast::{PackageItem, Program, Stmt};

use crate::memberdecl::{DeclAccess, DeclKind, MemberDecl};
use crate::sigrefs::{push_definition, sig_refs, type_refs};
use crate::surface::{ClassInfo, NewCtx, RefKind, RefStage, Surface};

#[must_use]
pub fn analyze_surface(src: &str, program: &Program) -> Surface {
    let mut surface = Surface::default();
    for package in &program.packages {
        let name = package.name.clone().unwrap_or_default();
        let imports = crate::extract_as::collect_imports(package);
        for item in &package.items {
            let PackageItem::Stmt(stmt) = item else {
                continue;
            };
            visit_stmt(src, &name, &imports, stmt, &mut surface);
        }
    }
    let script_imports: Vec<String> = program
        .statements
        .iter()
        .filter_map(|stmt| match stmt {
            Stmt::Import(import) => Some(import.path.clone()),
            _ => None,
        })
        .collect();
    for stmt in &program.statements {
        visit_stmt(src, "", &script_imports, stmt, &mut surface);
    }
    surface
}

/// Surface for one MXML `<fx:Script>` body: the script's top-level
/// functions/variables become members of the generated component
/// class (`class`), so signatures stage as `Signature`, variables
/// as `Field`, and bodies walk with the class scope. Offsets are
/// relative to the script text; the caller shifts them into the
/// `.mxml` file (see `Surface::shift`).
#[must_use]
pub(crate) fn analyze_script_surface(src: &str, program: &Program, class: &ClassInfo) -> Surface {
    let mut surface = Surface::default();
    let imports: Vec<String> = program
        .statements
        .iter()
        .filter_map(|stmt| match stmt {
            Stmt::Import(import) => Some(import.path.clone()),
            _ => None,
        })
        .collect();
    let empty_locals: HashSet<String> = HashSet::new();
    let empty_types: HashMap<String, String> = HashMap::new();
    let mut frame = crate::conflict::MemberFrame::default();
    let class_leaf = class
        .owner
        .rsplit('.')
        .next()
        .unwrap_or(&class.owner)
        .to_string();
    for stmt in &program.statements {
        match stmt {
            Stmt::Function(fun) => {
                script_function(
                    src,
                    &imports,
                    fun,
                    class,
                    &class_leaf,
                    &mut frame,
                    &empty_locals,
                    &empty_types,
                    &mut surface,
                );
            }
            Stmt::Var(var) => {
                if !crate::lint::has_access(&var.attrs) {
                    let ns = format!("{}:", class.owner);
                    for binding in &var.bindings {
                        crate::lint::namespace_warning(
                            &mut surface,
                            "var",
                            &binding.name,
                            binding.span.offset,
                            &ns,
                        );
                    }
                }
                for binding in &var.bindings {
                    frame.var_binding(
                        &mut surface,
                        &binding.name,
                        binding.span.offset,
                        crate::conflict::is_static(&var.attrs),
                        Some(&class_leaf),
                    );
                    surface.member_decls.push(MemberDecl {
                        owner: class.owner.clone(),
                        owner_is_interface: false,
                        name: binding.name.clone(),
                        kind: if var.is_const {
                            DeclKind::Const
                        } else {
                            DeclKind::Var
                        },
                        is_static: crate::conflict::is_static(&var.attrs),
                        is_override: false,
                        offset: binding.span.offset,
                        attrs_offset: var.span.offset,
                        access: DeclAccess::Public,
                    });
                    visit_binding(
                        src,
                        "",
                        &imports,
                        var.is_const,
                        binding,
                        Some(class),
                        &mut surface,
                    );
                }
            }
            _ => {}
        }
    }
    // Script field initializers report once (probed:
    // `new`/cast/call/ident in `<fx:Script>` fields), unlike
    // AS field initializers which report twice.
    for reference in &mut surface.refs {
        reference.repeat = 1;
    }
    surface
}

#[allow(
    clippy::too_many_arguments,
    reason = "shared walk context (src/imports/class/frame) threaded explicitly"
)]
fn script_function(
    src: &str,
    imports: &[String],
    fun: &asc_frontend::ast::FunctionDef,
    class: &ClassInfo,
    class_leaf: &str,
    frame: &mut crate::conflict::MemberFrame,
    empty_locals: &HashSet<String>,
    empty_types: &HashMap<String, String>,
    surface: &mut Surface,
) {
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
            Some(class_leaf),
            fun.sig.return_type.is_some(),
        );
        let is_ctor_shape = kind == crate::conflict::MemberFnKind::Method
            && !crate::conflict::is_static(&fun.attrs)
            && class_leaf == name.as_str();
        if !is_ctor_shape {
            surface.member_decls.push(MemberDecl {
                owner: class.owner.clone(),
                owner_is_interface: false,
                name: name.clone(),
                kind: match kind {
                    crate::conflict::MemberFnKind::Method => DeclKind::Method,
                    crate::conflict::MemberFnKind::Getter => DeclKind::Getter,
                    crate::conflict::MemberFnKind::Setter => DeclKind::Setter,
                },
                is_static: crate::conflict::is_static(&fun.attrs),
                is_override: fun.attrs.iter().any(|a| a == "override"),
                offset: fun.name_span.map_or(fun.span.offset, |s| s.offset),
                attrs_offset: fun.span.offset,
                access: DeclAccess::Public,
            });
        }
    }
    let fun_name = fun.name.as_deref().unwrap_or("anonymous");
    let is_ctor = crate::lint::is_constructor(fun_name, Some(class));
    sig_refs(
        src,
        "",
        imports,
        &fun.sig,
        Some(class),
        fun_name,
        is_ctor,
        surface,
    );
    crate::lint::script_function_namespace_warning(surface, fun, class, is_ctor);
    crate::body::walk_function_body(
        src,
        "",
        imports,
        fun,
        Some(class),
        empty_locals,
        empty_types,
        &HashSet::new(),
        surface,
    );
}

impl Surface {
    /// Shift every diagnostic offset (MXML script → file).
    /// Offset 0 is the positionless synthetic singleton (the
    /// reference's omitted-`trace` empty statement, Java
    /// `EmptyStatementNode`): it is not script-relative, so it
    /// stays 0 (rendered `(−1)` for MXML, see `diag`).
    pub(crate) fn shift(&mut self, base: usize) {
        for reference in &mut self.refs {
            for (offset, _) in &mut reference.diagnostics {
                if *offset != 0 {
                    *offset = offset.saturating_add(base);
                }
            }
            if let Some(check) = &mut reference.member_check {
                for (_, offset, _) in &mut check.chain {
                    *offset = offset.saturating_add(base);
                }
            }
        }
        for (offset, _) in &mut self.warnings {
            *offset = offset.saturating_add(base);
        }
        for candidate in &mut self.neg_uint {
            candidate.offset = candidate.offset.saturating_add(base);
        }
        for decl in &mut self.member_decls {
            decl.offset = decl.offset.saturating_add(base);
            decl.attrs_offset = decl.attrs_offset.saturating_add(base);
        }
    }
}

fn visit_stmt(src: &str, pkg: &str, imports: &[String], stmt: &Stmt, surface: &mut Surface) {
    match stmt {
        Stmt::Class(def) => {
            crate::conflict::top_class_def(
                surface,
                &def.name,
                def.name_span.map_or(def.span.offset, |s| s.offset),
            );
            crate::classwalk::visit_class(src, pkg, imports, def, surface);
        }
        Stmt::Interface(def) => {
            crate::conflict::top_interface_def(
                surface,
                &def.name,
                def.name_span.map_or(def.span.offset, |s| s.offset),
            );
            crate::classwalk::visit_interface(src, pkg, imports, def, surface);
        }
        Stmt::Function(fun) => {
            if let Some(name) = &fun.name {
                crate::conflict::top_function_def(
                    surface,
                    name,
                    fun.name_span.map_or(fun.span.offset, |s| s.offset),
                );
                push_definition(surface, pkg, name, &fun.attrs);
            }
            sig_refs(
                src,
                pkg,
                imports,
                &fun.sig,
                None,
                fun.name.as_deref().unwrap_or("anonymous"),
                false,
                surface,
            );
            let empty_locals: HashSet<String> = HashSet::new();
            let empty_types: HashMap<String, String> = HashMap::new();
            crate::body::walk_function_body(
                src,
                pkg,
                imports,
                fun,
                None,
                &empty_locals,
                &empty_types,
                &HashSet::new(),
                surface,
            );
        }
        Stmt::Var(var) => {
            for binding in &var.bindings {
                crate::conflict::top_var_binding(surface, &binding.name, binding.span.offset);
                push_definition(surface, pkg, &binding.name, &var.attrs);
                visit_binding(src, pkg, imports, var.is_const, binding, None, surface);
            }
        }
        Stmt::NamespaceDef {
            attrs,
            name,
            is_config: false,
            ..
        } => {
            push_definition(surface, pkg, name, attrs);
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
    crate::lint::binding_warnings(surface, is_const, binding, false);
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
