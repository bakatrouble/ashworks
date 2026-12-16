//! Compile-surface analysis over one parsed `.as` unit: the
//! externally visible top-level definitions and the declaration
//! surface type references (extends/implements, signatures, field
//! types, and `new` initializers), collected with source offsets so
//! `select` can emit reference-shaped compile diagnostics in stage
//! order.
//!
//! Java anchors:
//! - definitions: `As3Compiler.transferDefinitions`
//!   (`As3Compiler.java:1051-1096`) — class/interface/function/
//!   variable/namespace definitions unless `private`-attributed
//!   (`isNotPrivate`, `:996-1009`), config namespaces excluded.
//! - count check: `CompilerAPI.analyze` (`CompilerAPI.java:3044-3055`)
//!   for `SourcePath`/`SourceList`-owned units.
//! - messages: `flex2.compiler_en.properties` (`MoreThanOneDefinition`
//!   `:399`, `MustHaveOneDefinition` `:400`) and the ASC texts
//!   (`The definition of base class … was not found.`,
//!   `Interface … was not found.`,
//!   `Type was not found or was not a compile-time constant: …`,
//!   `Call to a possibly undefined method …`,
//!   `Access of undefined property …`,
//!   `Parameter initializer unknown or is not a compile-time
//!   constant.`), probed against the reference binary.
//! - rendering: `diag` (`ConsoleLogger.java:179-186,284-294`).

use asc_frontend::ast::{
    Expr, FunctionSig, InterfaceMember, PackageItem, Param, Program, Stmt, TypeExpression,
};

use crate::resolve::candidates_for;

/// Compilation stage a surface reference belongs to. Stages run
/// globally in this order (probed: a header error in any file
/// suppresses signature/field errors in every file, and so on).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RefStage {
    Header,
    Signature,
    Field,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum RefKind {
    BaseClass,
    Interface,
    Type,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum NewCtx {
    FieldInit,
    ParamDefault,
}

/// One unresolved-checkable surface reference: candidate dotted
/// names it may resolve to, and the `(byte offset, message body)`
/// diagnostics to emit (in order) when it resolves nowhere.
#[derive(Clone, Debug)]
pub struct SurfaceRef {
    pub stage: RefStage,
    pub candidates: Vec<String>,
    pub diagnostics: Vec<(usize, String)>,
}

/// Surface facts for one parsed unit.
#[derive(Clone, Debug, Default)]
pub struct Surface {
    /// Externally visible top-level definitions, colon form
    /// (`q:First`), source order, duplicates removed
    /// (`QNameList.add`, `QNameList.java:59-67`).
    pub definitions: Vec<String>,
    pub refs: Vec<SurfaceRef>,
}

/// Top-level playerglobal/builtins bound in the global scope
/// (`asc-frontend` `semantics::util::BUILTINS`, the type subset).
/// Qualified names are never builtins.
pub(crate) const BUILTINS: &[&str] = &[
    "Array",
    "Boolean",
    "Class",
    "Date",
    "Error",
    "ArgumentError",
    "DefinitionError",
    "EvalError",
    "RangeError",
    "ReferenceError",
    "SecurityError",
    "SyntaxError",
    "TypeError",
    "URIError",
    "VerifyError",
    "Function",
    "int",
    "uint",
    "Number",
    "Object",
    "RegExp",
    "String",
    "Vector",
    "XML",
    "XMLList",
    "Namespace",
    "QName",
    "Math",
];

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
    for stmt in &program.statements {
        visit_stmt(src, "", &[], stmt, &mut surface);
    }
    surface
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
            for member in &def.members {
                visit_member(src, pkg, imports, member, surface);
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
                sig_refs(src, pkg, imports, sig, surface);
            }
        }
        Stmt::Function(fun) => {
            if let Some(name) = &fun.name {
                push_definition(surface, pkg, name, &fun.attrs);
            }
            sig_refs(src, pkg, imports, &fun.sig, surface);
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

fn visit_member(src: &str, pkg: &str, imports: &[String], stmt: &Stmt, surface: &mut Surface) {
    match stmt {
        Stmt::Function(fun) => {
            sig_refs(src, pkg, imports, &fun.sig, surface);
        }
        Stmt::Var(var) => {
            for binding in &var.bindings {
                visit_binding(
                    src,
                    pkg,
                    imports,
                    binding.ty.as_ref(),
                    binding.init.as_ref(),
                    surface,
                );
            }
        }
        _ => {}
    }
}

fn visit_binding(
    src: &str,
    pkg: &str,
    imports: &[String],
    ty: Option<&TypeExpression>,
    init: Option<&Expr>,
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
        crate::news::collect_news(src, pkg, imports, init, NewCtx::FieldInit, surface);
    }
}

fn sig_refs(src: &str, pkg: &str, imports: &[String], sig: &FunctionSig, surface: &mut Surface) {
    for param in &sig.params {
        param_refs(src, pkg, imports, param, surface);
    }
    if let Some(ret) = &sig.return_type {
        type_refs(
            src,
            pkg,
            imports,
            ret,
            RefStage::Signature,
            RefKind::Type,
            surface,
        );
    }
}

fn param_refs(src: &str, pkg: &str, imports: &[String], param: &Param, surface: &mut Surface) {
    if let Some(ty) = &param.ty {
        type_refs(
            src,
            pkg,
            imports,
            ty,
            RefStage::Signature,
            RefKind::Type,
            surface,
        );
    }
    if let Some(default) = &param.default {
        crate::news::collect_news(src, pkg, imports, default, NewCtx::ParamDefault, surface);
    }
}

fn push_definition(surface: &mut Surface, pkg: &str, name: &str, attrs: &[String]) {
    if attrs.iter().any(|a| a == "private") {
        return;
    }
    let qualified = if pkg.is_empty() {
        name.to_string()
    } else {
        format!("{pkg}:{name}")
    };
    if !surface.definitions.contains(&qualified) {
        surface.definitions.push(qualified);
    }
}

pub(crate) fn type_refs(
    src: &str,
    pkg: &str,
    imports: &[String],
    ty: &TypeExpression,
    stage: RefStage,
    kind: RefKind,
    surface: &mut Surface,
) {
    type_refs_at(src, pkg, imports, ty, stage, kind, None, surface);
}

/// `anchor` is the outermost type's leaf offset: generic argument
/// errors report at the outer type's position (probed:
/// `Vector.<MissingElem>` anchors at `Vector`).
#[allow(
    clippy::too_many_arguments,
    reason = "anchor-threaded recursive type walk keeps the shared context explicit"
)]
fn type_refs_at(
    src: &str,
    pkg: &str,
    imports: &[String],
    ty: &TypeExpression,
    stage: RefStage,
    kind: RefKind,
    anchor: Option<usize>,
    surface: &mut Surface,
) {
    let _ = src;
    let base = &ty.base;
    let (leaf, leaf_off) = leaf_of(base);
    let anchor = anchor.unwrap_or_else(|| ty.span.offset + leaf_off);
    let unqualified = !base.contains('.') && !base.contains(':');
    if base != "*" && base != "void" && !(unqualified && BUILTINS.contains(&base.as_str())) {
        let body = match kind {
            RefKind::BaseClass => format!("The definition of base class {leaf} was not found."),
            RefKind::Interface => format!("Interface {leaf} was not found."),
            RefKind::Type => {
                format!("Type was not found or was not a compile-time constant: {leaf}.")
            }
        };
        surface.refs.push(SurfaceRef {
            stage,
            candidates: candidates_for(pkg, imports, base),
            diagnostics: vec![(anchor, body)],
        });
    }
    for arg in &ty.args {
        type_refs_at(
            src,
            pkg,
            imports,
            arg,
            stage,
            RefKind::Type,
            Some(anchor),
            surface,
        );
    }
}

/// `(leaf name, byte offset of the leaf within `base`)`.
fn leaf_of(base: &str) -> (&str, usize) {
    let mut cut = 0;
    if let Some(pos) = base.rfind('.') {
        cut = pos + 1;
    }
    if let Some(pos) = base.rfind("::") {
        cut = cut.max(pos + 2);
    }
    (&base[cut..], cut)
}
