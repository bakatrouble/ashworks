//! Real lowering: `asc-frontend` AST (typed) → [`crate::ast`] mini AST.
//!
//! The previous skeleton mapped only names, packages, bases, imports
//! and class-level metadata; member bodies and member-level metadata
//! stayed opaque (the `asc-frontend` parser drops `[...]` blocks, so
//! passes ran over skeletons and were no-ops in the driver). This
//! module lowers every member with its type, modifiers, metadata
//! (re-collected from source text via [`crate::metadata`]) and
//! initializer expressions, so all eight passes run over real
//! declarations and their rewrites reach the ABC emitter through
//! [`crate::rewrite`].
//!
//! Typed API (`asc-frontend` `typed` module): [`MiniCatalog`]
//! implements [`ClassCatalog`](asc_frontend::typed::ClassCatalog) over
//! the lowered program, giving SkinPart (inherited parts),
//! HostComponent (`WrongSkinPartType` via
//! [`is_subclass_of`](asc_frontend::type_lattice::is_subclass_of)) and
//! Embed (asset-base compat) a real hierarchy without touching SWC or
//! driver tables.

use std::collections::HashMap;

use asc_frontend::ast as A;
use asc_frontend::typed::{ClassCatalog, ClassView};

use crate::ast::{ClassDef, GetterDef, Member, MethodDef, Program, SetterDef, VarDef};
use crate::passes::ClassInfo;

/// Lower one `asc-frontend` program with its source text (needed to
/// re-collect the `[...]` metadata the parser drops, and to slice
/// initializer expressions verbatim).
#[must_use]
pub fn lower_typed(program: &A::Program, source: &str) -> Program {
    let scraped = crate::metadata::scrape(source);
    let mut out = Program {
        classes: Vec::new(),
    };
    for pkg in &program.packages {
        let package = pkg.name.clone().unwrap_or_default();
        let imports: Vec<String> = pkg
            .items
            .iter()
            .filter_map(|item| match item {
                A::PackageItem::Import(import) => Some(import.path.clone()),
                A::PackageItem::Stmt(_) => None,
            })
            .collect();
        for item in &pkg.items {
            let A::PackageItem::Stmt(stmt) = item else {
                continue;
            };
            lower_stmt(stmt, &package, &imports, &scraped, source, &mut out);
        }
    }
    for stmt in &program.statements {
        lower_stmt(stmt, "", &[], &scraped, source, &mut out);
    }
    out
}

fn slice(source: &str, offset: usize, len: usize) -> Option<String> {
    let end = offset.checked_add(len)?;
    if end <= source.len() && source.is_char_boundary(offset) && source.is_char_boundary(end) {
        Some(source[offset..end].to_string())
    } else {
        None
    }
}

fn expr_text(source: &str, expr: &A::Expr) -> Option<String> {
    slice(source, expr.span.offset, expr.span.len)
}

fn lower_stmt(
    stmt: &A::Stmt,
    package: &str,
    imports: &[String],
    scraped: &[crate::metadata::ScrapedMeta],
    source: &str,
    out: &mut Program,
) {
    match stmt {
        A::Stmt::Class(class) => {
            let mut def = ClassDef::new(&class.name);
            def.package = package.to_string();
            def.attrs.clone_from(&class.attrs);
            def.super_class = class
                .base
                .as_ref()
                .map(asc_frontend::ast::TypeExpression::qualified);
            def.interfaces = class
                .interfaces
                .iter()
                .map(asc_frontend::ast::TypeExpression::qualified)
                .collect();
            def.imports = imports.to_vec();
            def.metadata = crate::metadata::attach_with_source(scraped, source, class.span.offset);
            for member in &class.members {
                lower_member(member, &class.name, scraped, source, &mut def);
            }
            out.classes.push(def);
        }
        A::Stmt::Interface(iface) => {
            let mut def = ClassDef::new(&iface.name);
            def.package = package.to_string();
            def.attrs.clone_from(&iface.attrs);
            def.interfaces = iface
                .bases
                .iter()
                .map(asc_frontend::ast::TypeExpression::qualified)
                .collect();
            def.imports = imports.to_vec();
            def.metadata = crate::metadata::attach_with_source(scraped, source, iface.span.offset);
            out.classes.push(def);
        }
        _ => {}
    }
}

fn visibility(attrs: &[String]) -> crate::ast::Visibility {
    crate::ast::Visibility::from_attrs(attrs)
}

fn is_static(attrs: &[String]) -> bool {
    attrs.iter().any(|a| a == "static")
}

fn lower_member(
    member: &A::Stmt,
    class_name: &str,
    scraped: &[crate::metadata::ScrapedMeta],
    source: &str,
    def: &mut ClassDef,
) {
    match member {
        A::Stmt::Var(var) => {
            let metadata = crate::metadata::attach_with_source(scraped, source, var.span.offset);
            for binding in &var.bindings {
                def.members.push(Member::Var(VarDef {
                    name: binding.name.clone(),
                    ty: binding
                        .ty
                        .as_ref()
                        .map_or_else(|| "*".into(), asc_frontend::ast::TypeExpression::qualified),
                    is_static: is_static(&var.attrs),
                    vis: visibility(&var.attrs),
                    is_const: var.is_const,
                    metadata: metadata.clone(),
                    initializer: binding
                        .init
                        .as_ref()
                        .and_then(|init| expr_text(source, init)),
                    decl: String::new(),
                }));
            }
        }
        A::Stmt::Function(func) => {
            let Some(name) = func.name.clone() else {
                return;
            };
            let metadata = crate::metadata::attach_with_source(scraped, source, func.span.offset);
            let ty = func
                .sig
                .return_type
                .as_ref()
                .map_or_else(|| "*".into(), asc_frontend::ast::TypeExpression::qualified);
            let vis = visibility(&func.attrs);
            let statik = is_static(&func.attrs);
            if func.is_getter {
                def.members.push(Member::Getter(GetterDef {
                    name,
                    ty,
                    is_static: statik,
                    vis,
                    metadata,
                    decl: String::new(),
                }));
            } else if func.is_setter {
                // Setter `ty` is the parameter type (the return type
                // is always void) — uid-type checks key off it.
                let ty = func
                    .sig
                    .params
                    .first()
                    .and_then(|p| p.ty.as_ref())
                    .map_or_else(|| "*".into(), asc_frontend::ast::TypeExpression::qualified);
                def.members.push(Member::Setter(SetterDef {
                    name,
                    ty,
                    is_static: statik,
                    vis,
                    metadata,
                    decl: String::new(),
                }));
            } else {
                let mini_name = if name == *class_name {
                    "ctor".to_string()
                } else {
                    name
                };
                def.members.push(Member::Method(MethodDef {
                    name: mini_name,
                    body_summary: String::new(),
                    is_static: statik,
                    generated: false,
                    decl: String::new(),
                }));
            }
        }
        _ => {}
    }
}

/// Reflection info with intra-unit inheritance: own members plus members
/// inherited through `super_class` chains within the same lowered
/// program (mirrors `TypeAnalyzer`/`ClassInfo` for the single-unit
/// case; cross-unit hosts still need the driver type table).
#[must_use]
pub fn build_class_infos(program: &Program) -> HashMap<String, ClassInfo> {
    let by_name: HashMap<&str, &ClassDef> = program
        .classes
        .iter()
        .map(|c| (c.name.as_str(), c))
        .collect();
    let mut out = HashMap::new();
    for class in &program.classes {
        let mut info = ClassInfo {
            interfaces: class.interfaces.clone(),
            skin_parts: crate::skin_part::collect_inherited(class, program),
            ..Default::default()
        };
        // Own members first (insertion order), then inherited ones the
        // class does not override.
        for member in &class.members {
            let name = match member {
                Member::Var(v) => v.name.clone(),
                Member::Getter(g) => g.name.clone(),
                Member::Setter(s) => s.name.clone(),
                Member::Method(m) => m.name.clone(),
            };
            if !info.methods.contains(&name) {
                info.methods.push(name);
            }
        }
        let mut cursor = class.super_class.as_deref();
        let mut seen = 0;
        while let Some(base) = cursor {
            seen += 1;
            if seen > 64 {
                break;
            }
            let Some(parent) = by_name.get(base).or_else(|| {
                // `pkg.Base` may be referenced short.
                by_name.get(base.rsplit('.').next().unwrap_or(base))
            }) else {
                // External playerglobal bases: `EventDispatcher` (and
                // its display subclasses) implement `IEventDispatcher`
                // — the Bindable second pass must not re-implement it.
                let short = base.rsplit('.').next().unwrap_or(base);
                if matches!(
                    short,
                    "EventDispatcher" | "DisplayObject" | "InteractiveObject" | "Sprite"
                ) && !info
                    .interfaces
                    .iter()
                    .any(|i| i == "flash.events.IEventDispatcher")
                {
                    info.interfaces.push("flash.events.IEventDispatcher".into());
                }
                break;
            };
            for member in &parent.members {
                let name = match member {
                    Member::Var(v) => v.name.clone(),
                    Member::Getter(g) => g.name.clone(),
                    Member::Setter(s) => s.name.clone(),
                    Member::Method(m) => m.name.clone(),
                };
                if !info.methods.contains(&name) {
                    info.methods.push(name);
                }
            }
            for iface in &parent.interfaces {
                if !info.interfaces.contains(iface) {
                    info.interfaces.push(iface.clone());
                }
            }
            cursor = parent.super_class.as_deref();
        }
        expand_interface_bases(&mut info.interfaces, &by_name);
        out.insert(class.name.clone(), info);
    }
    out
}

/// Flatten in-program interface inheritance into `interfaces`:
/// each listed interface that is defined in this program
/// contributes its own bases, transitively. Mirrors Java
/// `Info.implementsInterface` (Info.java:301-335), which recurses
/// through direct interfaces (`extendsInterface` /
/// `implementsInterface` on `InterfaceInfo`) — e.g. implementing
/// `IDisp extends flash.events.IEventDispatcher` already
/// implements `IEventDispatcher` for the Bindable gate.
fn expand_interface_bases(interfaces: &mut Vec<String>, by_name: &HashMap<&str, &ClassDef>) {
    let mut queue: Vec<String> = interfaces.clone();
    let mut cursor = 0;
    while cursor < queue.len() {
        let iface = queue[cursor].clone();
        cursor += 1;
        let short = iface.rsplit('.').next().unwrap_or(&iface);
        let Some(def) = by_name.get(iface.as_str()).or_else(|| by_name.get(short)) else {
            continue;
        };
        for base in &def.interfaces {
            if !interfaces.contains(base) {
                interfaces.push(base.clone());
                queue.push(base.clone());
            }
        }
    }
}

/// [`ClassCatalog`] over one lowered program: the typed-API boundary
/// the passes code against instead of reading SWC or driver tables.
/// QNames are simple class names here (the mini AST keys members by
/// short name); dotted lookups match by short name deterministically.
#[derive(Debug, Clone, Copy)]
pub struct MiniCatalog<'a> {
    program: &'a Program,
}

impl<'a> MiniCatalog<'a> {
    #[must_use]
    pub fn new(program: &'a Program) -> Self {
        Self { program }
    }

    fn find(self, qname: &str) -> Option<&'a ClassDef> {
        let short = qname.rsplit(['.', ':']).next().unwrap_or(qname);
        let mut hits: Vec<&'a ClassDef> = self
            .program
            .classes
            .iter()
            .filter(|c| c.name == qname || c.name == short)
            .collect();
        hits.sort_by(|a, b| a.name.cmp(&b.name));
        hits.into_iter().next()
    }
}

impl ClassCatalog for MiniCatalog<'_> {
    fn class_view(&self, qname: &str) -> Option<ClassView> {
        self.find(qname).map(|c| ClassView {
            qname: if c.package.is_empty() {
                c.name.clone()
            } else {
                format!("{}.{}", c.package, c.name)
            },
            base: c.super_class.clone(),
            interfaces: c.interfaces.clone(),
            members: c
                .members
                .iter()
                .map(|m| match m {
                    Member::Var(v) => v.name.clone(),
                    Member::Getter(g) => g.name.clone(),
                    Member::Setter(s) => s.name.clone(),
                    Member::Method(m) => m.name.clone(),
                })
                .collect(),
        })
    }
}

/// Assignability check for skin-part types through any catalog
/// (conservative: unknown sides are dynamic, like the reference). Java
/// `HostComponentExtension` uses `isSubclassOf` here
/// (`HostComponentExtension.java:337`), so NOTYPE (`*`) never satisfies
/// the check (`As3Class.java:410-420`).
pub fn part_type_ok(part_ty: &str, host_ty: &str, catalog: &dyn ClassCatalog) -> bool {
    struct Adapter<'b> {
        catalog: &'b dyn ClassCatalog,
    }
    impl asc_frontend::type_lattice::ClassHierarchy for Adapter<'_> {
        fn base_of(&self, qname: &str) -> Option<String> {
            self.catalog.class_view(qname).and_then(|v| v.base)
        }
        fn interfaces_of(&self, qname: &str) -> Vec<String> {
            // Java recurses through `getInterfaceNames()` (`As3Class.java:450-481`).
            self.catalog
                .class_view(qname)
                .map_or_else(Vec::new, |v| v.interfaces)
        }
        fn is_known(&self, qname: &str) -> bool {
            self.catalog.class_view(qname).is_some()
        }
    }
    let adapter = Adapter { catalog };
    asc_frontend::type_lattice::is_subclass_of(part_ty, host_ty, &adapter)
}
