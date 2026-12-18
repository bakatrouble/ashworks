//! Parse-phase checks the `asc-frontend` parser does not make,
//! reported with the parse diagnostics (before any analysis,
//! matching the reference parser): `void` used as a binding/
//! parameter/catch type (`#1135`, only return types may be
//! `void`), `void` as a base/interface reference (`#1084`
//! expecting identifier), and a `package` block after
//! top-level statements (`#1083` package is unexpected).

use asc_frontend::ast::{
    Expr, ExprKind, ForInBinding, ForInit, FunctionSig, InterfaceMember, PackageItem, Program,
    Stmt, TypeExpression,
};
use asc_frontend::lexer::Span;

use crate::asc::compile::source_line;
use crate::asc::report::DiagRow;

/// All parse-phase check rows for one parsed program, in span
/// order.
#[must_use]
pub fn checks(program: &Program, file: &str, text: &str) -> Vec<DiagRow> {
    let mut rows: Vec<(usize, DiagRow)> = Vec::new();
    let mut spans: Vec<Span> = Vec::new();
    walk_stmts(&program.statements, &mut spans);
    for pkg in &program.packages {
        for item in &pkg.items {
            if let PackageItem::Stmt(stmt) = item {
                walk_stmts(std::slice::from_ref(stmt.as_ref()), &mut spans);
            }
        }
    }
    for span in spans {
        rows.push((
            span.offset,
            DiagRow::new(
                Some(1135),
                "Syntax error: void is not a valid type.".to_string(),
                file,
                span,
                &source_line(text, span.line),
            ),
        ));
    }
    let mut base_spans: Vec<Span> = Vec::new();
    collect_bases(&program.statements, &mut base_spans);
    for pkg in &program.packages {
        for item in &pkg.items {
            if let PackageItem::Stmt(stmt) = item {
                collect_bases(std::slice::from_ref(stmt.as_ref()), &mut base_spans);
            }
        }
    }
    for span in base_spans {
        rows.push((
            span.offset,
            DiagRow::new(
                Some(1084),
                "Syntax error: expecting identifier before void.".to_string(),
                file,
                span,
                &source_line(text, span.line),
            ),
        ));
    }
    if let Some(span) = package_after_stmt(program) {
        rows.push((
            span.offset,
            DiagRow::new(
                Some(1083),
                "Syntax error: package is unexpected.".to_string(),
                file,
                span,
                &source_line(text, span.line),
            ),
        ));
    }
    rows.sort_by_key(|(offset, _)| *offset);
    rows.into_iter().map(|(_, row)| row).collect()
}

fn is_void(ty: &TypeExpression) -> bool {
    ty.base == "void"
}

fn check_sig_void(sig: &FunctionSig, spans: &mut Vec<Span>) {
    for param in &sig.params {
        if let Some(ty) = &param.ty
            && is_void(ty)
        {
            spans.push(ty.span);
        }
        if let Some(default) = &param.default
            && let ExprKind::Function(def) = &default.kind
        {
            check_sig_void(&def.sig, spans);
            if let Some(body) = &def.body {
                walk_stmts(body, spans);
            }
        }
    }
}

fn walk_stmts(stmts: &[Stmt], spans: &mut Vec<Span>) {
    for stmt in stmts {
        match stmt {
            Stmt::Var(def) => {
                for binding in &def.bindings {
                    if let Some(ty) = &binding.ty
                        && is_void(ty)
                    {
                        spans.push(ty.span);
                    }
                    if let Some(init) = &binding.init {
                        walk_expr(init, spans);
                    }
                }
            }
            Stmt::Function(def) => {
                check_sig_void(&def.sig, spans);
                if let Some(body) = &def.body {
                    walk_stmts(body, spans);
                }
            }
            Stmt::Class(def) => walk_stmts(&def.members, spans),
            Stmt::Interface(def) => {
                for member in &def.members {
                    match member {
                        InterfaceMember::Method { sig, .. } => check_sig_void(sig, spans),
                        InterfaceMember::Init(body) => walk_stmts(body, spans),
                    }
                }
            }
            Stmt::Block(inner) => walk_stmts(inner, spans),
            Stmt::If {
                cond,
                then_branch,
                else_branch,
            } => {
                walk_expr(cond, spans);
                walk_stmts(std::slice::from_ref(then_branch.as_ref()), spans);
                if let Some(else_branch) = else_branch {
                    walk_stmts(std::slice::from_ref(else_branch.as_ref()), spans);
                }
            }
            Stmt::While { cond, body } | Stmt::DoWhile { cond, body } => {
                walk_expr(cond, spans);
                walk_stmts(std::slice::from_ref(body.as_ref()), spans);
            }
            Stmt::For { init, body, .. } => {
                if let Some(ForInit::Var(def)) = init {
                    let cloned = Stmt::Var(def.clone());
                    walk_stmts(std::slice::from_ref(&cloned), spans);
                } else if let Some(ForInit::Expr(expr)) = init {
                    walk_expr(expr, spans);
                }
                walk_stmts(std::slice::from_ref(body.as_ref()), spans);
            }
            Stmt::ForIn { binding, body, .. } => {
                if let ForInBinding::Var(def) = binding {
                    let cloned = Stmt::Var(def.clone());
                    walk_stmts(std::slice::from_ref(&cloned), spans);
                }
                walk_stmts(std::slice::from_ref(body.as_ref()), spans);
            }
            Stmt::Switch { scrutinee, cases } => {
                walk_expr(scrutinee, spans);
                for case in cases {
                    walk_stmts(&case.body, spans);
                }
            }
            Stmt::Try {
                body,
                catches,
                finally,
            } => walk_try(body, catches, finally.as_deref(), spans),
            Stmt::With { target, body } => {
                walk_expr(target, spans);
                walk_stmts(std::slice::from_ref(body.as_ref()), spans);
            }
            Stmt::Labeled { body, .. } => {
                walk_stmts(std::slice::from_ref(body.as_ref()), spans);
            }
            Stmt::Expr(expr) | Stmt::Throw(expr) | Stmt::DefaultXmlNamespace(expr) => {
                walk_expr(expr, spans);
            }
            Stmt::Return {
                expr: Some(expr), ..
            } => walk_expr(expr, spans),
            _ => {}
        }
    }
}

fn walk_try(
    body: &Stmt,
    catches: &[asc_frontend::ast::Catch],
    finally: Option<&Stmt>,
    spans: &mut Vec<Span>,
) {
    walk_stmts(std::slice::from_ref(body), spans);
    for catch in catches {
        if let Some(ty) = &catch.param.ty
            && is_void(ty)
        {
            spans.push(ty.span);
        }
        walk_stmts(std::slice::from_ref(catch.body.as_ref()), spans);
    }
    if let Some(finally) = finally {
        walk_stmts(std::slice::from_ref(finally), spans);
    }
}

fn walk_expr(expr: &Expr, spans: &mut Vec<Span>) {
    if let ExprKind::Function(def) = &expr.kind {
        check_sig_void(&def.sig, spans);
        if let Some(body) = &def.body {
            walk_stmts(body, spans);
        }
    }
}

fn collect_bases(stmts: &[Stmt], spans: &mut Vec<Span>) {
    for stmt in stmts {
        match stmt {
            Stmt::Class(def) => {
                if let Some(base) = &def.base
                    && is_void(base)
                {
                    spans.push(base.span);
                }
                for iface in &def.interfaces {
                    if is_void(iface) {
                        spans.push(iface.span);
                    }
                }
            }
            Stmt::Interface(def) => {
                for base in &def.bases {
                    if is_void(base) {
                        spans.push(base.span);
                    }
                }
            }
            Stmt::Block(inner) => collect_bases(inner, spans),
            _ => {}
        }
    }
}

/// First top-level statement offset (best effort per variant;
/// spanless statements like `;` do not count).
#[allow(
    clippy::match_same_arms,
    reason = "several variants expose their span differently but yield the same offset"
)]
fn stmt_offset(stmt: &Stmt) -> Option<usize> {
    match stmt {
        Stmt::Block(inner) => inner.iter().find_map(stmt_offset),
        Stmt::Expr(expr) | Stmt::Throw(expr) | Stmt::DefaultXmlNamespace(expr) => {
            Some(expr.span.offset)
        }
        Stmt::Var(def) => Some(def.span.offset),
        Stmt::Function(def) => Some(def.span.offset),
        Stmt::Class(def) => Some(def.span.offset),
        Stmt::Interface(def) => Some(def.span.offset),
        Stmt::If { cond, .. } | Stmt::While { cond, .. } => Some(cond.span.offset),
        Stmt::For { init, body, .. } => match init {
            Some(ForInit::Var(def)) => Some(def.span.offset),
            Some(ForInit::Expr(expr)) => Some(expr.span.offset),
            None => stmt_offset(body),
        },
        Stmt::ForIn { target, .. } | Stmt::With { target, .. } => Some(target.span.offset),
        Stmt::Switch { scrutinee, .. } => Some(scrutinee.span.offset),
        Stmt::DoWhile { body, .. } | Stmt::Try { body, .. } | Stmt::Labeled { body, .. } => {
            stmt_offset(body)
        }
        Stmt::Return { span, .. } | Stmt::Break { span, .. } => Some(span.offset),
        Stmt::Import(imp) => Some(imp.span.offset),
        Stmt::UseNamespace { span, .. } => Some(span.offset),
        Stmt::NamespaceDef { span, .. } => Some(span.offset),
        _ => None,
    }
}

/// The first `package` block that follows a top-level
/// statement, if any (the reference parser rejects packages
/// after script statements began, reporting only the first).
fn package_after_stmt(program: &Program) -> Option<Span> {
    let first_stmt = program.statements.iter().filter_map(stmt_offset).min()?;
    program
        .packages
        .iter()
        .map(|pkg| pkg.span)
        .filter(|span| span.offset > first_stmt)
        .min_by_key(|span| span.offset)
}
