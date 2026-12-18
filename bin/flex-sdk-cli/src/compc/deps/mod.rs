//! Per-use dependency classification (`i`/`n`/`s`/`e`) over the real AS3
//! tree — the `CompilationUnit` sets `Swc.buildLibrary` copies into the
//! catalog (`Swc.java:199-202`: inheritance, types, namespaces,
//! expressions).
//!
//! Java populates the sets from ASC's `FlowAnalyzer` unresolved
//! references: a name whose slot lookup fails is recorded
//! (`FlowAnalyzer.java:656-660`), flushed to `ce`/`body` (both `s`,
//! `As3Compiler.java:606-607`) at type annotations, to `rt` (`e`) at
//! expression flush points, and to `ns` (`n`) at namespace points.
//! Inheritance comes from `InheritanceEvaluator` instead.
//!
//! Phase matters: package-level functions/vars evaluate in the
//! Inheritance phase (`As3Compiler.java:524-533`) against a fresh
//! global scope, so *every* named type there — builtins included —
//! is unresolved (except `void`/`*`). Class/interface bodies evaluate
//! in the Else phase (`As3Compiler.java:596-609`), where the core
//! intrinsic types (`Context.java:1054-1217`) have bound slots and
//! never appear, while playerglobal types without intrinsic slots
//! (`Date`, `XML`, …) stay unresolved. Probe-measured against
//! reference compc in member/signature/local/catch/expression
//! positions; the resolved set is identical in all of them.
//!
//! Approximation: value-position bare identifiers resolve only
//! through imports (locals/members/globals would need full scope
//! tracking); `new` callees also qualify same-package. Parameter
//! defaults are not walked.

use std::collections::HashSet;

use DependencyKind::{Expression, Inheritance, Signature};
use asc_frontend::ast as A;
use flex_as3::dependencies::{Dependency, DependencyKind};

/// Never a dependency in any phase: `*` is the no-type name
/// (`Context.java:1042`) and `void` a bound intrinsic
/// (`GlobalBuilder.java:287`).
pub(super) const NEVER: &[&str] = &["void", "*"];
/// Core intrinsic types with bound slots in the Else phase
/// (`Context.java:1054-1217`: Object, Array, Boolean, String, Class,
/// Function, int, uint, Number), plus `Namespace`, which the
/// probes above find resolved in every Else-phase position.
pub(super) const RESOLVED: &[&str] = &[
    "Object",
    "String",
    "int",
    "uint",
    "Number",
    "Boolean",
    "Array",
    "Function",
    "Class",
    "Namespace",
];
/// Playerglobal types with no intrinsic slot: unresolved (hence
/// recorded bare) even in the Else phase.
pub(super) const UNRESOLVED_BUILTINS: &[&str] = &[
    "Date", "Error", "JSON", "Math", "QName", "RegExp", "XML", "XMLList",
];
pub(super) const VECTOR_QNAME: &str = "__AS3__.vec:Vector";

#[derive(Clone, Copy)]
pub(super) struct Ctx<'a> {
    pub(super) imports: &'a [String],
    pub(super) package: Option<&'a str>,
    /// Inheritance-phase (package-level) evaluation context.
    pub(super) pkg_level: bool,
    pub(super) own: &'a HashSet<String>,
}

impl Ctx<'_> {
    fn pkg(&self) -> Self {
        Self {
            pkg_level: true,
            ..*self
        }
    }
    pub(super) fn body(&self) -> Self {
        Self {
            pkg_level: false,
            ..*self
        }
    }
}

/// Qualify a name through imports / same-package / builtin rules.
/// Bare `Vector` maps to its `__AS3__.vec` QName in the
/// Inheritance phase only (parameterized `Vector.<T>` always does;
/// see `type_dep`). `same_package` gates the bare-name package
/// fallback (value identifiers pass `false`).
pub(super) fn qualify(name: &str, ctx: &Ctx, same_package: bool) -> Option<String> {
    let name = name.trim();
    if name.is_empty() || NEVER.contains(&name) {
        return None;
    }
    let simple = name.rsplit(['.', ':']).next().unwrap_or(name);
    if !name.contains(['.', ':']) {
        if ctx.own.contains(name) {
            return None;
        }
        if let Some(import) = ctx
            .imports
            .iter()
            .find(|i| !i.contains('*') && i.rsplit('.').next() == Some(name))
        {
            return Some(to_colon(&import.replace(':', ".")));
        }
        if name == "Vector" {
            return ctx.pkg_level.then(|| VECTOR_QNAME.to_string());
        }
        if RESOLVED.contains(&name) {
            return if ctx.pkg_level {
                Some(name.to_string())
            } else {
                None
            };
        }
        if UNRESOLVED_BUILTINS.contains(&name) {
            return Some(name.to_string());
        }
        if !same_package {
            return None;
        }
        return Some(match ctx.package {
            Some(pkg) if !pkg.is_empty() => to_colon(&format!("{pkg}.{name}")),
            _ => name.to_string(),
        });
    }
    let dotted = to_colon(&name.replace(':', "."));
    // Fully-qualified reference to an own-unit definition resolves in
    // the unit frame, like the bare form.
    if let Some(pkg) = ctx.package
        && !pkg.is_empty()
        && dotted == format!("{pkg}:{simple}")
        && ctx.own.contains(simple)
    {
        return None;
    }
    Some(dotted)
}

/// Dotted name → reference QName (`com.acme.Foo` → `com.acme:Foo`).
#[must_use]
pub fn to_colon(name: &str) -> String {
    if name.contains(':') {
        return name.to_string();
    }
    match name.rfind('.') {
        Some(dot) => {
            let mut out = name.to_string();
            out.replace_range(dot..=dot, ":");
            out
        }
        None => name.to_string(),
    }
}

pub(super) fn push(out: &mut Vec<Dependency>, qname: String, kind: DependencyKind) {
    out.push(Dependency::new(qname, kind));
}

pub(super) fn type_dep(
    ty: &A::TypeExpression,
    ctx: &Ctx,
    kind: DependencyKind,
    out: &mut Vec<Dependency>,
) {
    if ty.base == "Vector" {
        // Parameterized Vector is unresolved in every phase; bare
        // Vector only in the Inheritance phase (Context.java:1301-1315).
        if !ty.args.is_empty() || ctx.pkg_level {
            push(out, VECTOR_QNAME.to_string(), kind);
        }
    } else if let Some(qname) = qualify(&ty.base, ctx, true) {
        push(out, qname, kind);
    }
    for arg in &ty.args {
        type_dep(arg, ctx, kind, out);
    }
}

pub(super) fn inherit_dep(ty: &A::TypeExpression, ctx: &Ctx, out: &mut Vec<Dependency>) {
    // Explicit `extends Object` records exactly like the implicit
    // form (InheritanceEvaluator.java:145-171).
    if ty.base == "Object" {
        push(out, "Object".to_string(), Inheritance);
    } else if let Some(qname) = qualify(&ty.base, ctx, true) {
        push(out, qname, Inheritance);
    }
}

mod walk;

use walk::{class_deps, function_deps, interface_deps, var_deps, walk_expr};

/// Simple names of every top-level definition in the unit. Own-unit
/// definitions bind in the unit frame, so references to them (self
/// types, sibling types) resolve and record no dependency.
fn own_def_names(program: &A::Program) -> HashSet<String> {
    fn from_stmt(stmt: &A::Stmt, own: &mut HashSet<String>) {
        match stmt {
            A::Stmt::Class(class) => {
                own.insert(class.name.clone());
            }
            A::Stmt::Interface(iface) => {
                own.insert(iface.name.clone());
            }
            A::Stmt::Function(func) => {
                if let Some(name) = &func.name {
                    own.insert(name.clone());
                }
            }
            A::Stmt::Var(var) => {
                for binding in &var.bindings {
                    own.insert(binding.name.clone());
                }
            }
            A::Stmt::NamespaceDef { name, .. } => {
                own.insert(name.clone());
            }
            _ => {}
        }
    }
    let mut own = HashSet::new();
    for pkg in &program.packages {
        for item in &pkg.items {
            if let A::PackageItem::Stmt(stmt) = item {
                from_stmt(stmt, &mut own);
            }
        }
    }
    for stmt in &program.statements {
        from_stmt(stmt, &mut own);
    }
    own
}

fn top_level_deps(stmt: &A::Stmt, ctx: &Ctx, out: &mut Vec<Dependency>) {
    // Package-level items evaluate in the Inheritance phase
    // (pkg_level); class/interface bodies are deferred to Else.
    match stmt {
        A::Stmt::Class(class) => class_deps(class, ctx, out),
        A::Stmt::Interface(iface) => interface_deps(iface, ctx, out),
        A::Stmt::Function(function) => function_deps(function, &ctx.pkg(), out),
        A::Stmt::Var(var) => var_deps(var, &ctx.pkg(), out),
        A::Stmt::NamespaceDef {
            value: Some(expr), ..
        } => walk_expr(expr, &ctx.pkg(), out),
        _ => {}
    }
}

/// Dependency list for one source unit (all of its top-level
/// definitions, in source order).
#[must_use]
pub fn unit_dependencies(program: &A::Program) -> Vec<Dependency> {
    let mut out = Vec::new();
    let own = own_def_names(program);
    for pkg in &program.packages {
        let imports: Vec<String> = pkg
            .items
            .iter()
            .filter_map(|item| match item {
                A::PackageItem::Import(import) => Some(import.path.clone()),
                A::PackageItem::Stmt(_) => None,
            })
            .collect();
        let ctx = Ctx {
            imports: &imports,
            package: pkg.name.as_deref(),
            pkg_level: false,
            own: &own,
        };
        for item in &pkg.items {
            if let A::PackageItem::Stmt(stmt) = item {
                top_level_deps(stmt, &ctx, &mut out);
            }
        }
    }
    if !program.statements.is_empty() {
        let imports: Vec<String> = program
            .statements
            .iter()
            .filter_map(|stmt| match stmt {
                A::Stmt::Import(import) => Some(import.path.clone()),
                _ => None,
            })
            .collect();
        let ctx = Ctx {
            imports: &imports,
            package: None,
            pkg_level: false,
            own: &own,
        };
        for stmt in &program.statements {
            top_level_deps(stmt, &ctx, &mut out);
        }
    }
    dedup(out)
}

fn dedup(deps: Vec<Dependency>) -> Vec<Dependency> {
    let mut seen: HashSet<(String, DependencyKind)> = HashSet::new();
    let mut out = Vec::new();
    for dep in deps {
        if seen.insert((dep.qname.clone(), dep.kind)) {
            out.push(dep);
        }
    }
    out
}

/// Split a deduped dependency list into the four catalog sets, each in
/// first-use order (the catalog renderer applies the Java `HashSet` walk).
#[must_use]
pub fn split(deps: &[Dependency]) -> [Vec<String>; 4] {
    let mut inheritance = Vec::new();
    let mut types = Vec::new();
    let mut namespaces = vec!["AS3".to_string()];
    let mut expressions = Vec::new();
    for dep in deps {
        let target = match dep.kind {
            Inheritance => &mut inheritance,
            Signature => &mut types,
            DependencyKind::Namespace => &mut namespaces,
            Expression => &mut expressions,
        };
        if !target.contains(&dep.qname) {
            target.push(dep.qname.clone());
        }
    }
    [inheritance, types, namespaces, expressions]
}
