//! Program walking for compile-surface collection: packages,
//! classes and script-style statements (`analyze_surface`), and
//! MXML `<fx:Script>` programs (`analyze_script_surface`), split
//! out of `surface` (which owns the shared ref/stage types).
//!
//! Ported onto `asc_frontend::visit::Visit` in FLEX-306: the
//! hand `visit_stmt` recursion is the `SurfaceWalker` visitor
//! below (class/interface member hooks in `classwalk`), with
//! dispatch shaped by walker state — script mode (MXML
//! `<fx:Script>` bodies) and the class-context stack decide
//! what a statement means, replacing the hand signatures'
//! threaded `pkg`/`imports`/`class`/`frame` parameters.

use std::collections::{HashMap, HashSet};

use asc_frontend::ast::{
    ClassDef, FunctionDef, InterfaceDef, InterfaceMember, PackageItem, Program, Stmt, StmtKind,
};
use asc_frontend::visit::Visit;

use crate::asdoc::conflict::MemberFrame;
use crate::asdoc::memberdecl::{DeclAccess, DeclKind, MemberDecl};
use crate::asdoc::sigrefs::{push_definition, sig_refs};
use crate::asdoc::surface::{ClassInfo, Surface};

/// One class/interface context on the walker stack: the
/// `ClassInfo` (classes only) plus the duplicate-definition
/// `MemberFrame` and display owner the hand walkers
/// threaded separately.
pub(crate) struct ClassCtx {
    pub(crate) info: Option<ClassInfo>,
    pub(crate) owner: String,
    pub(crate) frame: MemberFrame,
}

pub(crate) struct SurfaceWalker<'a> {
    pub(crate) src: &'a str,
    /// Package of the statements being visited (set per
    /// package by `visit_program`).
    pub(crate) pkg: String,
    pub(crate) imports: Vec<String>,
    pub(crate) surface: Surface,
    pub(crate) class_stack: Vec<ClassCtx>,
    /// `Some` in MXML `<fx:Script>` mode: top-level
    /// functions/variables become members of this class.
    pub(crate) script_class: Option<&'a ClassInfo>,
    pub(crate) script_frame: MemberFrame,
}

#[must_use]
pub fn analyze_surface(src: &str, program: &Program) -> Surface {
    let mut walker = SurfaceWalker {
        src,
        pkg: String::new(),
        imports: Vec::new(),
        surface: Surface::default(),
        class_stack: Vec::new(),
        script_class: None,
        script_frame: MemberFrame::default(),
    };
    walker.visit_program(program);
    walker.surface
}

/// Surface for one MXML `<fx:Script>` body: the script's top-level
/// functions/variables become members of the generated component
/// class (`class`), so signatures stage as `Signature`, variables
/// as `Field`, and bodies walk with the class scope. Offsets are
/// relative to the script text; the caller shifts them into the
/// `.mxml` file (see `Surface::shift`).
#[must_use]
pub(crate) fn analyze_script_surface(src: &str, program: &Program, class: &ClassInfo) -> Surface {
    let mut walker = SurfaceWalker {
        src,
        pkg: String::new(),
        imports: Vec::new(),
        surface: Surface::default(),
        class_stack: Vec::new(),
        script_class: Some(class),
        script_frame: MemberFrame::default(),
    };
    walker.imports = program
        .statements
        .iter()
        .filter_map(|stmt| match &stmt.kind {
            StmtKind::Import(import) => Some(import.path.to_string()),
            _ => None,
        })
        .collect();
    for stmt in &program.statements {
        walker.visit_stmt(stmt);
    }
    let mut surface = walker.surface;
    // Script field initializers report once (probed:
    // `new`/cast/call/ident in `<fx:Script>` fields), unlike
    // AS field initializers which report twice.
    for reference in &mut surface.refs {
        reference.repeat = 1;
    }
    surface
}

impl<'ast> Visit<'ast> for SurfaceWalker<'_> {
    fn visit_program(&mut self, program: &'ast Program) {
        for package in &program.packages {
            self.pkg = package.name.map_or_default(|s| s.to_string());
            self.imports = crate::asdoc::extract_as::collect_imports(package);
            for item in &package.items {
                if let PackageItem::Stmt(stmt) = item {
                    self.visit_stmt(stmt);
                }
            }
        }
        self.pkg = String::new();
        self.imports = program
            .statements
            .iter()
            .filter_map(|stmt| match &stmt.kind {
                StmtKind::Import(import) => Some(import.path.to_string()),
                _ => None,
            })
            .collect();
        for stmt in &program.statements {
            self.visit_stmt(stmt);
        }
    }

    fn visit_stmt(&mut self, stmt: &'ast Stmt) {
        if self.script_class.is_some() {
            self.script_stmt(stmt);
        } else if self.class_stack.is_empty() {
            self.top_stmt(stmt);
        } else {
            self.member_stmt(stmt);
        }
    }

    fn visit_class_def(&mut self, def: &'ast ClassDef) {
        self.class_entry(def);
    }

    fn visit_interface_def(&mut self, def: &'ast InterfaceDef) {
        self.interface_entry(def);
    }

    fn visit_interface_member(&mut self, member: &'ast InterfaceMember) {
        self.interface_member_entry(member);
    }
}

impl SurfaceWalker<'_> {
    fn top_stmt(&mut self, stmt: &Stmt) {
        match &stmt.kind {
            StmtKind::Class(def) => {
                crate::asdoc::conflict::top_class_def(
                    &mut self.surface,
                    &def.name,
                    def.name_span.map_or(def.span.offset, |s| s.offset),
                );
                self.visit_class_def(def);
            }
            StmtKind::Interface(def) => {
                crate::asdoc::conflict::top_interface_def(
                    &mut self.surface,
                    &def.name,
                    def.name_span.map_or(def.span.offset, |s| s.offset),
                );
                self.visit_interface_def(def);
            }
            StmtKind::Function(fun) => {
                if let Some(name) = &fun.name {
                    crate::asdoc::conflict::top_function_def(
                        &mut self.surface,
                        name,
                        fun.name_span.map_or(fun.span.offset, |s| s.offset),
                    );
                    push_definition(&mut self.surface, &self.pkg, name, &fun.attrs);
                }
                sig_refs(
                    self.src,
                    &self.pkg,
                    &self.imports,
                    &fun.sig,
                    None,
                    fun.name.as_deref().unwrap_or("anonymous"),
                    false,
                    &mut self.surface,
                );
                let empty_locals: HashSet<String> = HashSet::new();
                let empty_types: HashMap<String, String> = HashMap::new();
                crate::asdoc::body::walk_function_body(
                    self.src,
                    &self.pkg,
                    &self.imports,
                    fun,
                    None,
                    &empty_locals,
                    &empty_types,
                    &HashSet::new(),
                    &mut self.surface,
                );
            }
            StmtKind::Var(var) => {
                for binding in &var.bindings {
                    crate::asdoc::conflict::top_var_binding(
                        &mut self.surface,
                        &binding.name,
                        binding.span.offset,
                    );
                    push_definition(&mut self.surface, &self.pkg, &binding.name, &var.attrs);
                    crate::asdoc::fielddefault::visit_binding(
                        self.src,
                        &self.pkg,
                        &self.imports,
                        var.is_const,
                        binding,
                        None,
                        &mut self.surface,
                        true,
                    );
                }
            }
            StmtKind::NamespaceDef {
                attrs,
                name,
                is_config: false,
                ..
            } => {
                push_definition(&mut self.surface, &self.pkg, name, attrs);
            }
            _ => {}
        }
    }

    fn script_stmt(&mut self, stmt: &Stmt) {
        let class = self
            .script_class
            .unwrap_or_else(|| unreachable!("script_stmt without script class"));
        match &stmt.kind {
            StmtKind::Function(fun) => {
                self.script_function(fun, class);
            }
            StmtKind::Var(var) => {
                if !crate::asdoc::lint::has_access(&var.attrs) {
                    let ns = format!("{}:", class.owner);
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
                let class_leaf = class
                    .owner
                    .rsplit('.')
                    .next()
                    .unwrap_or(&class.owner)
                    .to_string();
                for binding in &var.bindings {
                    self.script_frame.var_binding(
                        &mut self.surface,
                        &binding.name,
                        binding.span.offset,
                        crate::asdoc::conflict::is_static(&var.attrs),
                        Some(&class_leaf),
                    );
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
                        access: DeclAccess::Public,
                    });
                    crate::asdoc::fielddefault::visit_binding(
                        self.src,
                        "",
                        &self.imports,
                        var.is_const,
                        binding,
                        Some(class),
                        &mut self.surface,
                        false,
                    );
                }
            }
            _ => {}
        }
    }

    fn script_function(&mut self, fun: &FunctionDef, class: &ClassInfo) {
        let frame = &mut self.script_frame;
        let class_leaf = class
            .owner
            .rsplit('.')
            .next()
            .unwrap_or(&class.owner)
            .to_string();
        if let Some(name) = &fun.name {
            let kind = if fun.is_getter {
                crate::asdoc::conflict::MemberFnKind::Getter
            } else if fun.is_setter {
                crate::asdoc::conflict::MemberFnKind::Setter
            } else {
                crate::asdoc::conflict::MemberFnKind::Method
            };
            frame.function_member(
                &mut self.surface,
                kind,
                name,
                fun.name_span.map_or(fun.span.offset, |s| s.offset),
                crate::asdoc::conflict::is_static(&fun.attrs),
                Some(&class_leaf),
                fun.sig.return_type.is_some(),
            );
            let is_ctor_shape = kind == crate::asdoc::conflict::MemberFnKind::Method
                && !crate::asdoc::conflict::is_static(&fun.attrs)
                && class_leaf == name.as_str();
            if !is_ctor_shape {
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
                    access: DeclAccess::Public,
                });
            }
        }
        let fun_name = fun.name.as_deref().unwrap_or("anonymous");
        let is_ctor = crate::asdoc::lint::is_constructor(fun_name, Some(class));
        sig_refs(
            self.src,
            "",
            &self.imports,
            &fun.sig,
            Some(class),
            fun_name,
            is_ctor,
            &mut self.surface,
        );
        crate::asdoc::lint::script_function_namespace_warning(
            &mut self.surface,
            fun,
            class,
            is_ctor,
        );
        let empty_locals: HashSet<String> = HashSet::new();
        let empty_types: HashMap<String, String> = HashMap::new();
        crate::asdoc::body::walk_function_body(
            self.src,
            "",
            &self.imports,
            fun,
            Some(class),
            &empty_locals,
            &empty_types,
            &HashSet::new(),
            &mut self.surface,
        );
    }
}
