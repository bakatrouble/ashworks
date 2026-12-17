//! `asc`-alone name checks the open-world `asc-frontend` resolver
//! deliberately does not make: implicit `Object` bases and `-use`
//! namespace presence. The reference runs with no playerglobal
//! definitions, so a class/interface with no explicit base fails
//! at the program position, and an unknown `-use` namespace fails
//! like an unknown `use namespace` directive.

use std::collections::BTreeSet;

use asc_frontend::ast::{
    Expr, ExprKind, FunctionDef, FunctionSig, InterfaceMember, PackageItem, Program, Stmt,
    TypeExpression,
};
use asc_frontend::lexer::Span;

/// Short names of every class/interface defined in `programs`.
#[must_use]
pub fn defined_type_names(programs: &[&Program]) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for program in programs {
        collect_stmts(&program.statements, &mut names);
        for pkg in &program.packages {
            for item in &pkg.items {
                if let PackageItem::Stmt(stmt) = item {
                    collect_stmts(std::slice::from_ref(stmt.as_ref()), &mut names);
                }
            }
        }
    }
    names
}

fn collect_stmts(stmts: &[Stmt], names: &mut BTreeSet<String>) {
    for stmt in stmts {
        match stmt {
            Stmt::Class(def) => {
                names.insert(def.name.clone());
            }
            Stmt::Interface(def) => {
                names.insert(def.name.clone());
            }
            Stmt::Block(inner) => collect_stmts(inner, names),
            _ => {}
        }
    }
}

/// Whether any source declares `namespace <name>` (any form).
#[must_use]
pub fn namespace_declared(programs: &[&Program], name: &str) -> bool {
    programs.iter().any(|program| {
        program_has_namespace(&program.statements, name)
            || program.packages.iter().any(|pkg| {
                pkg.items.iter().any(|item| match item {
                    PackageItem::Stmt(stmt) => stmt_has_namespace(stmt.as_ref(), name),
                    PackageItem::Import(_) => false,
                })
            })
    })
}

fn stmt_has_namespace(stmt: &Stmt, name: &str) -> bool {
    match stmt {
        Stmt::NamespaceDef { name: declared, .. } => declared == name,
        Stmt::Block(inner) => inner.iter().any(|s| stmt_has_namespace(s, name)),
        _ => false,
    }
}

fn program_has_namespace(stmts: &[Stmt], name: &str) -> bool {
    stmts.iter().any(|s| stmt_has_namespace(s, name))
}

/// Undefined annotation type references (`#1046` in the reference:
/// `var`/`const` binding types, function parameter and return
/// types, recursively through type arguments). Cast/`is`/
/// `instanceof` types are not checked (the reference stays silent
/// there in asc-alone mode). Returns `(short name, span)` per
/// undefined reference; `*` and `void` never error.
#[must_use]
pub fn undefined_annotation_types(
    program: &Program,
    defined: &BTreeSet<String>,
) -> Vec<(String, Span)> {
    let mut out = Vec::new();
    walk_stmts(&program.statements, defined, &mut out);
    for pkg in &program.packages {
        for item in &pkg.items {
            if let PackageItem::Stmt(stmt) = item {
                walk_stmts(std::slice::from_ref(stmt.as_ref()), defined, &mut out);
            }
        }
    }
    out
}

fn check_type(ty: &TypeExpression, defined: &BTreeSet<String>, out: &mut Vec<(String, Span)>) {
    check_type_inner(ty, defined, out, None);
}

/// `Vector.<T>` is a type template: the reference does not flag
/// `Vector` itself, and an unknown argument reports at the whole
/// type's position with the argument's name (`ConstantEvaluator`
/// diagnostic type name for the template).
fn check_type_inner(
    ty: &TypeExpression,
    defined: &BTreeSet<String>,
    out: &mut Vec<(String, Span)>,
    anchor: Option<Span>,
) {
    let short = ty.base.rsplit('.').next().unwrap_or(&ty.base);
    let is_vector_template = short == "Vector" && !ty.args.is_empty();
    if !is_vector_template
        && !short.is_empty()
        && short != "*"
        && short != "void"
        && !defined.contains(short)
    {
        let span = anchor.unwrap_or_else(|| {
            let mut span = ty.span;
            if let Some(dot) = ty.base.rfind('.') {
                span.column += u32::try_from(dot + 1).unwrap_or(0);
            }
            span
        });
        out.push((short.to_string(), span));
    }
    let anchor = anchor.or(Some(ty.span));
    for arg in &ty.args {
        check_type_inner(arg, defined, out, anchor);
    }
}

fn check_sig(sig: &FunctionSig, defined: &BTreeSet<String>, out: &mut Vec<(String, Span)>) {
    for param in &sig.params {
        if let Some(ty) = &param.ty {
            check_type(ty, defined, out);
        }
        if let Some(default) = &param.default {
            walk_expr(default, defined, out);
        }
    }
    if let Some(ty) = &sig.return_type {
        check_type(ty, defined, out);
    }
}

fn walk_function(def: &FunctionDef, defined: &BTreeSet<String>, out: &mut Vec<(String, Span)>) {
    check_sig(&def.sig, defined, out);
    if let Some(body) = &def.body {
        walk_stmts(body, defined, out);
    }
}

fn walk_stmts(stmts: &[Stmt], defined: &BTreeSet<String>, out: &mut Vec<(String, Span)>) {
    for stmt in stmts {
        match stmt {
            Stmt::Var(def) => walk_var_def(def, defined, out),
            Stmt::Function(def) => walk_function(def, defined, out),
            Stmt::Class(def) => walk_stmts(&def.members, defined, out),
            Stmt::Interface(def) => {
                // Interface bases are main-phase (`#1045`/`#1142`),
                // not constant-evaluator `#1046` (`alone::site_rows`).
                for member in &def.members {
                    match member {
                        InterfaceMember::Method { sig, .. } => check_sig(sig, defined, out),
                        InterfaceMember::Init(body) => walk_stmts(body, defined, out),
                    }
                }
            }
            Stmt::Block(inner) => walk_stmts(inner, defined, out),
            Stmt::If {
                cond,
                then_branch,
                else_branch,
            } => {
                walk_expr(cond, defined, out);
                walk_stmts(std::slice::from_ref(then_branch.as_ref()), defined, out);
                if let Some(else_branch) = else_branch {
                    walk_stmts(std::slice::from_ref(else_branch.as_ref()), defined, out);
                }
            }
            Stmt::While { cond, body } | Stmt::DoWhile { cond, body } => {
                walk_cond_body(cond, body, defined, out);
            }
            Stmt::For {
                init,
                cond,
                step,
                body,
            } => {
                if let Some(init) = init {
                    match init {
                        asc_frontend::ast::ForInit::Var(def) => {
                            walk_stmts(std::slice::from_ref(&Stmt::Var(def.clone())), defined, out);
                        }
                        asc_frontend::ast::ForInit::Expr(expr) => walk_expr(expr, defined, out),
                    }
                }
                if let Some(cond) = cond {
                    walk_expr(cond, defined, out);
                }
                if let Some(step) = step {
                    walk_expr(step, defined, out);
                }
                walk_stmts(std::slice::from_ref(body.as_ref()), defined, out);
            }
            Stmt::ForIn { target, body, .. } => {
                walk_cond_body(target, body, defined, out);
            }
            Stmt::Switch { scrutinee, cases } => {
                walk_expr(scrutinee, defined, out);
                for case in cases {
                    walk_stmts(&case.body, defined, out);
                }
            }
            Stmt::Try {
                body,
                catches,
                finally,
            } => {
                walk_stmts(std::slice::from_ref(body.as_ref()), defined, out);
                for catch in catches {
                    if let Some(ty) = &catch.param.ty {
                        check_type(ty, defined, out);
                    }
                    walk_stmts(std::slice::from_ref(catch.body.as_ref()), defined, out);
                }
                if let Some(finally) = finally {
                    walk_stmts(std::slice::from_ref(finally.as_ref()), defined, out);
                }
            }
            Stmt::With { target, body } => {
                walk_expr(target, defined, out);
                walk_stmts(std::slice::from_ref(body.as_ref()), defined, out);
            }
            Stmt::Labeled { body, .. } => {
                walk_stmts(std::slice::from_ref(body.as_ref()), defined, out);
            }
            Stmt::Expr(expr) | Stmt::Throw(expr) | Stmt::DefaultXmlNamespace(expr) => {
                walk_expr(expr, defined, out);
            }
            Stmt::Return {
                expr: Some(expr), ..
            } => walk_expr(expr, defined, out),
            _ => {}
        }
    }
}

fn walk_var_def(
    def: &asc_frontend::ast::VarDef,
    defined: &BTreeSet<String>,
    out: &mut Vec<(String, Span)>,
) {
    for binding in &def.bindings {
        if let Some(ty) = &binding.ty {
            check_type(ty, defined, out);
        }
        if let Some(init) = &binding.init {
            walk_expr(init, defined, out);
        }
    }
}

fn walk_cond_body(
    expr: &Expr,
    body: &Stmt,
    defined: &BTreeSet<String>,
    out: &mut Vec<(String, Span)>,
) {
    walk_expr(expr, defined, out);
    walk_stmts(std::slice::from_ref(body), defined, out);
}

fn walk_expr(expr: &Expr, defined: &BTreeSet<String>, out: &mut Vec<(String, Span)>) {
    if let ExprKind::Function(def) = &expr.kind {
        walk_function(def, defined, out);
    }
}
