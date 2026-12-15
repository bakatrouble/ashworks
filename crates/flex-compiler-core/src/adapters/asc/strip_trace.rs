//! `trace(...)` statement stripping for the ASC adapter (see the
//! `generate` tail in `mod.rs`).

/// Drop bare `trace(...)` expression statements (reference
/// `NodeFactory.callExpression` with `omitTrace`: a bare-`trace` call —
/// member expression with null base and a `GetExpression(Identifier
/// "trace")` selector — becomes an empty statement). Only statement
/// position is rewritten; a `trace(...)` nested inside another expression
/// keeps its call.
/// Strip bare trace statements when omit-trace is effective
/// (`omit && !debug`): the analysis-phase mirror of the
/// generate-phase tail in `mod.rs`.
pub(crate) fn strip_trace_if_omitted(
    program: &mut asc_frontend::ast::Program,
    omit: bool,
    debug: bool,
) {
    if omit && !debug {
        strip_trace_statements(program);
    }
}

pub(crate) fn strip_trace_statements(program: &mut asc_frontend::ast::Program) {
    use asc_frontend::ast::{Expr, ExprKind, PackageItem, Stmt};
    fn is_bare_trace(expr: &Expr) -> bool {
        matches!(
            &expr.kind,
            ExprKind::Call { callee, .. }
                if matches!(callee.as_ref().kind, ExprKind::Ident(ref name) if name == "trace")
        )
    }
    fn strip_block(stmts: &mut [Stmt]) {
        // The reference replaces the call with an empty statement, so the
        // statement count is preserved (`;` keeps its slot).
        for stmt in stmts.iter_mut() {
            strip_stmt(stmt);
            if let Stmt::Expr(expr) = stmt
                && is_bare_trace(expr)
            {
                *stmt = Stmt::Empty;
            }
        }
    }
    fn strip_stmt(stmt: &mut Stmt) {
        match stmt {
            Stmt::Block(stmts) => strip_block(stmts),
            Stmt::Function(function) => {
                if let Some(body) = function.body.as_mut() {
                    strip_block(body);
                }
            }
            Stmt::Class(class) => {
                for member in &mut class.members {
                    strip_stmt(member);
                }
            }
            Stmt::If {
                then_branch,
                else_branch,
                ..
            } => {
                strip_stmt(then_branch);
                if let Some(other) = else_branch {
                    strip_stmt(other);
                }
            }
            Stmt::While { body, .. }
            | Stmt::With { body, .. }
            | Stmt::Labeled { body, .. }
            | Stmt::DoWhile { body, .. }
            | Stmt::For { body, .. }
            | Stmt::ForIn { body, .. } => {
                strip_stmt(body);
            }
            Stmt::Switch { cases, .. } => {
                for case in cases {
                    strip_block(&mut case.body);
                }
            }
            Stmt::Try {
                body,
                catches,
                finally,
            } => {
                strip_stmt(body);
                for catch in catches {
                    strip_stmt(&mut catch.body);
                }
                if let Some(last) = finally {
                    strip_stmt(last);
                }
            }
            Stmt::Expr(_)
            | Stmt::Empty
            | Stmt::Var(_)
            | Stmt::Return { .. }
            | Stmt::Break { .. }
            | Stmt::Continue { .. }
            | Stmt::Throw(_)
            | Stmt::Import(_)
            | Stmt::Include(_)
            | Stmt::Interface(_)
            | Stmt::UseNamespace { .. }
            | Stmt::SuperCall { .. }
            | Stmt::DefaultXmlNamespace(_)
            | Stmt::NamespaceDef { .. }
            | Stmt::UsePragma(_)
            | Stmt::BinaryDef(_)
            | Stmt::Error(_) => {}
        }
    }
    for package in &mut program.packages {
        for item in &mut package.items {
            if let PackageItem::Stmt(stmt) = item {
                strip_stmt(stmt);
            }
        }
    }
    strip_block(&mut program.statements);
}
