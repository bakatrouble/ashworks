//! `asc`-alone name checks the open-world `asc-frontend` resolver
//! deliberately does not make: implicit `Object` bases and `-use`
//! namespace presence. The reference runs with no playerglobal
//! definitions, so a class/interface with no explicit base fails
//! at the program position, and an unknown `-use` namespace fails
//! like an unknown `use namespace` directive.

use std::collections::BTreeSet;

use ash_asc_parser::ast::StmtKind;
use ash_asc_parser::ast::{
    Expr, ExprKind, FunctionDef, FunctionSig, InterfaceMember, PackageItem, Program, Stmt, TypeRef,
};
use ash_asc_parser::lexer::Span;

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
        match &stmt.kind {
            StmtKind::Class(def) => {
                names.insert(def.name.to_string());
            }
            StmtKind::Interface(def) => {
                names.insert(def.name.to_string());
            }
            StmtKind::Block(inner) => collect_stmts(inner, names),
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
    match &stmt.kind {
        StmtKind::NamespaceDef { name: declared, .. } => declared == name,
        StmtKind::Block(inner) => inner.iter().any(|s| stmt_has_namespace(s, name)),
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
    collect_types(program, defined, Collect::All)
}

/// Which annotation-type sites a walk collects: function
/// signature types (parameters/return) evaluate before function
/// bodies in the reference's constant-evaluator phase, binding
/// types (var/const/catch) after (`ConstantEvaluator`
/// `PreprocessDefinitionTypeInfo` vs binding evaluation).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Collect {
    All,
    Sig,
    Binding,
}

/// Signature-type undefined references only.
#[must_use]
pub fn undefined_sig_types(program: &Program, defined: &BTreeSet<String>) -> Vec<(String, Span)> {
    collect_types(program, defined, Collect::Sig)
}

/// Binding-type undefined references only.
#[must_use]
pub fn undefined_binding_types(
    program: &Program,
    defined: &BTreeSet<String>,
) -> Vec<(String, Span)> {
    collect_types(program, defined, Collect::Binding)
}

fn collect_types(
    program: &Program,
    defined: &BTreeSet<String>,
    mode: Collect,
) -> Vec<(String, Span)> {
    let mut out = Vec::new();
    walk_stmts(&program.statements, defined, mode, &mut out);
    for pkg in &program.packages {
        for item in &pkg.items {
            if let PackageItem::Stmt(stmt) = item {
                walk_stmts(std::slice::from_ref(stmt.as_ref()), defined, mode, &mut out);
            }
        }
    }
    out
}

fn check_type(ty: &TypeRef, defined: &BTreeSet<String>, out: &mut Vec<(String, Span)>) {
    check_type_with_anchor(ty, defined, out, None);
}

/// `Vector.<T>` is a type template: the reference does not flag
/// `Vector` itself, and an unknown argument reports at the whole
/// type's position with the argument's name (`ConstantEvaluator`
/// diagnostic type name for the template).
fn check_type_with_anchor(
    ty: &TypeRef,
    defined: &BTreeSet<String>,
    out: &mut Vec<(String, Span)>,
    anchor: Option<Span>,
) {
    let head = ty.head();
    let short = head.rsplit('.').next().unwrap_or(&head);
    let is_vector_template = short == "Vector" && !ty.args().is_empty();
    if !is_vector_template
        && !short.is_empty()
        && short != "*"
        && short != "void"
        && !defined.contains(short)
    {
        let span = anchor.unwrap_or_else(|| {
            let mut span = ty.span;
            if let Some(dot) = head.rfind('.') {
                span.column += u32::try_from(dot + 1).unwrap_or(0);
            }
            span
        });
        out.push((short.to_string(), span));
    }
    let anchor = anchor.or(Some(ty.span));
    for arg in ty.args() {
        check_type_with_anchor(arg, defined, out, anchor);
    }
}

fn check_sig(
    sig: &FunctionSig,
    defined: &BTreeSet<String>,
    mode: Collect,
    out: &mut Vec<(String, Span)>,
) {
    for param in &sig.params {
        if mode != Collect::Binding
            && let Some(ty) = &param.ty
        {
            check_type(ty, defined, out);
        }
        if let Some(default) = &param.default {
            walk_expr(default, defined, mode, out);
        }
    }
    if mode != Collect::Binding
        && let Some(ty) = &sig.return_type
    {
        check_type(ty, defined, out);
    }
}

fn walk_function(
    def: &FunctionDef,
    defined: &BTreeSet<String>,
    mode: Collect,
    out: &mut Vec<(String, Span)>,
) {
    check_sig(&def.sig, defined, mode, out);
    if let Some(body) = &def.body {
        walk_stmts(body, defined, mode, out);
    }
}

fn walk_stmts(
    stmts: &[Stmt],
    defined: &BTreeSet<String>,
    mode: Collect,
    out: &mut Vec<(String, Span)>,
) {
    for stmt in stmts {
        match &stmt.kind {
            StmtKind::Var(def) => walk_var_def(def, defined, mode, out),
            StmtKind::Function(def) => walk_function(def, defined, mode, out),
            StmtKind::Class(def) => walk_stmts(&def.members, defined, mode, out),
            StmtKind::Interface(def) => {
                // Interface bases are main-phase (`#1045`/`#1142`),
                // not constant-evaluator `#1046` (`alone::site_rows`).
                for member in &def.members {
                    match member {
                        InterfaceMember::Method { sig, .. } => check_sig(sig, defined, mode, out),
                        InterfaceMember::Init(body) => walk_stmts(body, defined, mode, out),
                    }
                }
            }
            StmtKind::Block(inner) => walk_stmts(inner, defined, mode, out),
            StmtKind::If {
                cond,
                then_branch,
                else_branch,
            } => {
                walk_expr(cond, defined, mode, out);
                walk_stmts(
                    std::slice::from_ref(then_branch.as_ref()),
                    defined,
                    mode,
                    out,
                );
                if let Some(else_branch) = else_branch {
                    walk_stmts(
                        std::slice::from_ref(else_branch.as_ref()),
                        defined,
                        mode,
                        out,
                    );
                }
            }
            StmtKind::While { cond, body } | StmtKind::DoWhile { cond, body } => {
                walk_condition_statement(cond, body, defined, mode, out);
            }
            StmtKind::For {
                init,
                cond,
                step,
                body,
            } => walk_for(
                init.as_ref(),
                cond.as_ref(),
                step.as_ref(),
                body,
                defined,
                mode,
                out,
            ),
            StmtKind::ForIn { target, body, .. } => {
                walk_condition_statement(target, body, defined, mode, out);
            }
            StmtKind::Switch { scrutinee, cases } => {
                walk_expr(scrutinee, defined, mode, out);
                for case in cases {
                    walk_stmts(&case.body, defined, mode, out);
                }
            }
            StmtKind::Try {
                body,
                catches,
                finally,
            } => walk_try(body, catches, finally.as_deref(), defined, mode, out),
            StmtKind::With { target, body } => {
                walk_expr(target, defined, mode, out);
                walk_stmts(std::slice::from_ref(body.as_ref()), defined, mode, out);
            }
            StmtKind::Labeled { body, .. } => {
                walk_stmts(std::slice::from_ref(body.as_ref()), defined, mode, out);
            }
            StmtKind::Expr(expr) | StmtKind::Throw(expr) | StmtKind::DefaultXmlNamespace(expr) => {
                walk_expr(expr, defined, mode, out);
            }
            StmtKind::Return {
                expr: Some(expr), ..
            } => walk_expr(expr, defined, mode, out),
            _ => {}
        }
    }
}

fn walk_for(
    init: Option<&ash_asc_parser::ast::ForInit>,
    cond: Option<&Expr>,
    step: Option<&Expr>,
    body: &Stmt,
    defined: &BTreeSet<String>,
    mode: Collect,
    out: &mut Vec<(String, Span)>,
) {
    if let Some(init) = init {
        match init {
            ash_asc_parser::ast::ForInit::Var(def) => {
                walk_stmts(
                    std::slice::from_ref(&Stmt::new(StmtKind::Var(def.clone()))),
                    defined,
                    mode,
                    out,
                );
            }
            ash_asc_parser::ast::ForInit::Expr(expr) => walk_expr(expr, defined, mode, out),
        }
    }
    if let Some(cond) = cond {
        walk_expr(cond, defined, mode, out);
    }
    if let Some(step) = step {
        walk_expr(step, defined, mode, out);
    }
    walk_stmts(std::slice::from_ref(body), defined, mode, out);
}

fn walk_try(
    body: &Stmt,
    catches: &[ash_asc_parser::ast::Catch],
    finally: Option<&Stmt>,
    defined: &BTreeSet<String>,
    mode: Collect,
    out: &mut Vec<(String, Span)>,
) {
    walk_stmts(std::slice::from_ref(body), defined, mode, out);
    for catch in catches {
        if mode != Collect::Sig
            && let Some(ty) = &catch.param.ty
        {
            check_type(ty, defined, out);
        }
        walk_stmts(
            std::slice::from_ref(catch.body.as_ref()),
            defined,
            mode,
            out,
        );
    }
    if let Some(finally) = finally {
        walk_stmts(std::slice::from_ref(finally), defined, mode, out);
    }
}

fn walk_var_def(
    def: &ash_asc_parser::ast::VarDef,
    defined: &BTreeSet<String>,
    mode: Collect,
    out: &mut Vec<(String, Span)>,
) {
    for binding in &def.bindings {
        if mode != Collect::Sig
            && let Some(ty) = &binding.ty
        {
            check_type(ty, defined, out);
        }
        if let Some(init) = &binding.init {
            walk_expr(init, defined, mode, out);
        }
    }
}

fn walk_condition_statement(
    expr: &Expr,
    body: &Stmt,
    defined: &BTreeSet<String>,
    mode: Collect,
    out: &mut Vec<(String, Span)>,
) {
    walk_expr(expr, defined, mode, out);
    walk_stmts(std::slice::from_ref(body), defined, mode, out);
}

fn walk_expr(
    expr: &Expr,
    defined: &BTreeSet<String>,
    mode: Collect,
    out: &mut Vec<(String, Span)>,
) {
    if let ExprKind::Function(def) = &expr.kind {
        walk_function(def, defined, mode, out);
    }
}
