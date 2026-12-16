//! Program walking for compile-surface collection: packages,
//! classes and script-style statements (`analyze_surface`), and
//! MXML `<fx:Script>` programs (`analyze_script_surface`), split
//! out of `surface` (which owns the shared ref/stage types).

use std::collections::{HashMap, HashSet};

use asc_frontend::ast::{Expr, InterfaceMember, PackageItem, Program, Stmt, TypeExpression};

use crate::sigrefs::{push_definition, sig_refs, type_refs};
use crate::surface::{ClassInfo, NewCtx, RefKind, RefStage, Surface, class_info};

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
    for stmt in &program.statements {
        match stmt {
            Stmt::Function(fun) => {
                sig_refs(src, "", &imports, &fun.sig, Some(class), &mut surface);
                crate::body::walk_function_body(
                    src,
                    "",
                    &imports,
                    fun,
                    Some(class),
                    &empty_locals,
                    &empty_types,
                    &mut surface,
                );
            }
            Stmt::Var(var) => {
                for binding in &var.bindings {
                    visit_binding(
                        src,
                        "",
                        &imports,
                        binding.ty.as_ref(),
                        binding.init.as_ref(),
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

impl Surface {
    /// Shift every diagnostic offset (MXML script → file).
    pub(crate) fn shift(&mut self, base: usize) {
        for reference in &mut self.refs {
            for (offset, _) in &mut reference.diagnostics {
                *offset = offset.saturating_add(base);
            }
            if let Some(check) = &mut reference.member_check {
                for (_, offset, _) in &mut check.chain {
                    *offset = offset.saturating_add(base);
                }
            }
        }
    }
}

fn visit_stmt(src: &str, pkg: &str, imports: &[String], stmt: &Stmt, surface: &mut Surface) {
    match stmt {
        Stmt::Class(def) => {
            push_definition(surface, pkg, &def.name, &def.attrs);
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
            for member in &def.members {
                visit_member(src, pkg, imports, member, Some(&info), surface);
            }
        }
        Stmt::Interface(def) => {
            push_definition(surface, pkg, &def.name, &def.attrs);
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
            for member in &def.members {
                let InterfaceMember::Method { sig, .. } = member else {
                    continue;
                };
                sig_refs(src, pkg, imports, sig, None, surface);
            }
        }
        Stmt::Function(fun) => {
            if let Some(name) = &fun.name {
                push_definition(surface, pkg, name, &fun.attrs);
            }
            sig_refs(src, pkg, imports, &fun.sig, None, surface);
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
                surface,
            );
        }
        Stmt::Var(var) => {
            for binding in &var.bindings {
                push_definition(surface, pkg, &binding.name, &var.attrs);
                visit_binding(
                    src,
                    pkg,
                    imports,
                    binding.ty.as_ref(),
                    binding.init.as_ref(),
                    None,
                    surface,
                );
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
fn visit_member(
    src: &str,
    pkg: &str,
    imports: &[String],
    stmt: &Stmt,
    class: Option<&ClassInfo>,
    surface: &mut Surface,
) {
    match stmt {
        Stmt::Function(fun) => {
            sig_refs(src, pkg, imports, &fun.sig, class, surface);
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
                surface,
            );
        }
        Stmt::Var(var) => {
            for binding in &var.bindings {
                visit_binding(
                    src,
                    pkg,
                    imports,
                    binding.ty.as_ref(),
                    binding.init.as_ref(),
                    class,
                    surface,
                );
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
fn visit_binding(
    src: &str,
    pkg: &str,
    imports: &[String],
    ty: Option<&TypeExpression>,
    init: Option<&Expr>,
    class: Option<&ClassInfo>,
    surface: &mut Surface,
) {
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
        };
        crate::news::collect_news(src, pkg, imports, init, NewCtx::FieldInit, &scope, surface);
    }
}
