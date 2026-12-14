//! Per-use dependency classification (`i`/`n`/`s`/`e`) over the real AS3
//! tree — the `CompilationUnit` sets `Swc.buildLibrary` copies into the
//! catalog (`inheritance`, `types`, `namespaces`, `expressions`).
//!
//! Approximation note: the reference populates these sets during ASC's
//! `FlowAnalyzer`; this walker covers declaration inheritance, declared
//! member/parameter/return types and value-position names resolvable
//! through imports. Bodies are walked structurally, so local variables
//! never qualify as dependencies.

use std::collections::HashSet;

use asc_frontend::ast as A;
use flex_as3::dependencies::{Dependency, DependencyKind};

/// Types that never enter the reference sets (playerglobal builtins are
/// resolved without a dependency edge).
const BUILTINS: &[&str] = &[
    "void",
    "*",
    "Object",
    "String",
    "int",
    "uint",
    "Number",
    "Boolean",
    "Array",
    "Function",
    "Class",
    "RegExp",
    "XML",
    "XMLList",
    "Namespace",
    "QName",
    "Date",
    "Error",
    "Math",
    "AS3",
    "JSON",
    "Vector",
];

fn is_builtin(name: &str) -> bool {
    BUILTINS.contains(&name)
}

/// Qualify a possibly-bare name through explicit imports. Dotted names pass
/// through; bare names resolve against an imported simple name.
fn qualify(name: &str, imports: &[String], package: Option<&str>) -> Option<String> {
    let name = name.trim();
    if name.is_empty() || name.contains('*') || is_builtin(name) {
        return None;
    }
    if name.contains('.') || name.contains(':') {
        let dotted = name.replace(':', ".");
        return Some(to_colon(&dotted));
    }
    if let Some(import) = imports
        .iter()
        .find(|import| !import.contains('*') && import.rsplit('.').next() == Some(name))
    {
        return Some(to_colon(&import.replace(':', ".")));
    }
    // Same-package resolution (`Bar` sees `Foo` without an import).
    package.map(|pkg| to_colon(&format!("{pkg}.{name}")))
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

fn type_dep(
    ty: &A::TypeExpression,
    imports: &[String],
    package: Option<&str>,
    out: &mut Vec<Dependency>,
) {
    if let Some(qname) = qualify(&ty.base, imports, package) {
        out.push(Dependency::new(qname, DependencyKind::Signature));
    }
    for arg in &ty.args {
        type_dep(arg, imports, package, out);
    }
}

/// Structural expression walk: value-position identifiers resolve through
/// imports; `new T` contributes `T`.
fn walk_expr(expr: &A::Expr, imports: &[String], package: Option<&str>, out: &mut Vec<Dependency>) {
    match &expr.kind {
        A::ExprKind::Ident(name) => {
            if let Some(qname) = qualify(name, imports, None) {
                out.push(Dependency::new(qname, DependencyKind::Expression));
            }
        }
        A::ExprKind::Member { base, selector } => {
            walk_expr(base, imports, package, out);
            if let A::SelectorKind::Computed(inner) = &selector.kind {
                walk_expr(inner, imports, package, out);
            }
        }
        A::ExprKind::New { callee, args } => {
            if let Some(name) = name_of(callee)
                && let Some(qname) = qualify(&name, imports, package)
            {
                out.push(Dependency::new(qname, DependencyKind::Expression));
            }
            walk_expr(callee, imports, package, out);
            for arg in args {
                walk_expr(arg, imports, package, out);
            }
        }
        A::ExprKind::Call { callee, args } => {
            walk_expr(callee, imports, package, out);
            for arg in args {
                walk_expr(arg, imports, package, out);
            }
        }
        A::ExprKind::Array(items) | A::ExprKind::Paren(items) => {
            for item in items {
                walk_expr(item, imports, package, out);
            }
        }
        A::ExprKind::Object(fields) => {
            for (_, value) in fields {
                walk_expr(value, imports, package, out);
            }
        }
        A::ExprKind::Assign { target, value, .. } => {
            walk_expr(target, imports, package, out);
            walk_expr(value, imports, package, out);
        }
        A::ExprKind::Binary { left, right, .. } => {
            walk_expr(left, imports, package, out);
            walk_expr(right, imports, package, out);
        }
        A::ExprKind::Unary { operand, .. }
        | A::ExprKind::Delete(operand)
        | A::ExprKind::Void(operand)
        | A::ExprKind::Box(operand)
        | A::ExprKind::ToObject(operand) => walk_expr(operand, imports, package, out),
        A::ExprKind::Conditional {
            cond,
            then_branch,
            else_branch,
        } => {
            walk_expr(cond, imports, package, out);
            walk_expr(then_branch, imports, package, out);
            walk_expr(else_branch, imports, package, out);
        }
        A::ExprKind::Coerce { expr: inner, .. } => walk_expr(inner, imports, package, out),
        A::ExprKind::Vector { ty, items } => {
            type_dep(ty, imports, package, out);
            for item in items {
                walk_expr(item, imports, package, out);
            }
        }
        A::ExprKind::As { value, ty }
        | A::ExprKind::Is { value, ty }
        | A::ExprKind::InstanceOf { value, ty } => {
            walk_expr(value, imports, package, out);
            type_dep(ty, imports, package, out);
        }
        A::ExprKind::Function(f) => {
            for stmt in f.body.iter().flatten() {
                walk_stmt(stmt, imports, package, out);
            }
        }
        A::ExprKind::Qualified(q) => {
            if let Some(qualifier) = &q.qualifier {
                walk_expr(qualifier, imports, package, out);
            }
            if let Some(computed) = &q.computed {
                walk_expr(computed, imports, package, out);
            }
        }
        A::ExprKind::Xml { parts, .. } => {
            for part in parts {
                if let A::XmlPart::Expr(inner) = part {
                    walk_expr(inner, imports, package, out);
                }
            }
        }
        _ => {}
    }
}

fn walk_stmt(stmt: &A::Stmt, imports: &[String], package: Option<&str>, out: &mut Vec<Dependency>) {
    match stmt {
        A::Stmt::Expr(expr)
        | A::Stmt::Return {
            expr: Some(expr), ..
        }
        | A::Stmt::Throw(expr) => {
            walk_expr(expr, imports, package, out);
        }
        A::Stmt::SuperCall { args, .. } => {
            for arg in args {
                walk_expr(arg, imports, package, out);
            }
        }
        A::Stmt::Block(stmts) => {
            for stmt in stmts {
                walk_stmt(stmt, imports, package, out);
            }
        }
        A::Stmt::If {
            cond,
            then_branch,
            else_branch,
        } => {
            walk_expr(cond, imports, package, out);
            walk_stmt(then_branch, imports, package, out);
            if let Some(otherwise) = else_branch {
                walk_stmt(otherwise, imports, package, out);
            }
        }
        A::Stmt::While { cond, body } => {
            walk_expr(cond, imports, package, out);
            walk_stmt(body, imports, package, out);
        }
        A::Stmt::For {
            init,
            cond,
            step,
            body,
        } => {
            if let Some(A::ForInit::Expr(expr)) = init {
                walk_expr(expr, imports, package, out);
            }
            if let Some(cond) = cond {
                walk_expr(cond, imports, package, out);
            }
            if let Some(step) = step {
                walk_expr(step, imports, package, out);
            }
            walk_stmt(body, imports, package, out);
        }
        A::Stmt::Var(var) => {
            for binding in &var.bindings {
                if let Some(init) = &binding.init {
                    walk_expr(init, imports, package, out);
                }
            }
        }
        _ => {}
    }
}

/// Simple dotted name of an `Ident`/`Member` chain (`Security`,
/// `flash.display.Sprite`), else `None`.
fn name_of(expr: &A::Expr) -> Option<String> {
    match &expr.kind {
        A::ExprKind::Ident(name) => Some(name.clone()),
        A::ExprKind::Member { base, selector } => {
            let base = name_of(base)?;
            match &selector.kind {
                A::SelectorKind::Name(name) => Some(format!("{base}.{name}")),
                _ => None,
            }
        }
        _ => None,
    }
}

/// Dependency list for one source unit (all of its classes, in order).
#[must_use]
pub fn unit_dependencies(program: &A::Program) -> Vec<Dependency> {
    let mut out = Vec::new();
    let Some(pkg) = program.packages.first() else {
        return out;
    };
    let pkg_name = pkg.name.clone();
    let imports: Vec<String> = pkg
        .items
        .iter()
        .filter_map(|item| match item {
            A::PackageItem::Import(import) => Some(import.path.clone()),
            A::PackageItem::Stmt(_) => None,
        })
        .collect();
    for item in &pkg.items {
        if let A::PackageItem::Stmt(stmt) = item
            && let A::Stmt::Class(class) = stmt.as_ref()
        {
            class_deps(class, &imports, pkg_name.as_deref(), &mut out);
        }
    }
    dedup(out)
}

fn class_deps(
    class: &A::ClassDef,
    imports: &[String],
    package: Option<&str>,
    out: &mut Vec<Dependency>,
) {
    if class.name.is_empty() {
        return;
    }
    match &class.base {
        Some(base) => {
            if let Some(qname) = qualify(&base.base, imports, package) {
                out.push(Dependency::new(qname, DependencyKind::Inheritance));
            }
        }
        None => out.push(Dependency::new("Object", DependencyKind::Inheritance)),
    }
    for interface in &class.interfaces {
        if let Some(qname) = qualify(&interface.base, imports, package) {
            out.push(Dependency::new(qname, DependencyKind::Inheritance));
        }
    }
    for member in &class.members {
        match member {
            A::Stmt::Var(var) => {
                for binding in &var.bindings {
                    if let Some(ty) = &binding.ty {
                        type_dep(ty, imports, package, out);
                    }
                    if let Some(init) = &binding.init {
                        walk_expr(init, imports, package, out);
                    }
                }
            }
            A::Stmt::Function(function) => {
                for param in &function.sig.params {
                    if let Some(ty) = &param.ty {
                        type_dep(ty, imports, package, out);
                    }
                }
                if let Some(ret) = &function.sig.return_type {
                    type_dep(ret, imports, package, out);
                }
                for stmt in function.body.iter().flatten() {
                    walk_stmt(stmt, imports, package, out);
                }
            }
            _ => {}
        }
    }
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
    use DependencyKind::{Expression, Inheritance, Namespace, Signature};
    let mut inheritance = Vec::new();
    let mut types = Vec::new();
    let mut namespaces = vec!["AS3".to_string()];
    let mut expressions = Vec::new();
    for dep in deps {
        let target = match dep.kind {
            Inheritance => &mut inheritance,
            Signature => &mut types,
            Namespace => &mut namespaces,
            Expression => &mut expressions,
        };
        if !target.contains(&dep.qname) {
            target.push(dep.qname.clone());
        }
    }
    [inheritance, types, namespaces, expressions]
}
