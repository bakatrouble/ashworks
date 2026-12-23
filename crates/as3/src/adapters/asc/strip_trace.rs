//! `trace(...)` statement stripping for the ASC adapter (see the
//! `generate` tail in `mod.rs`).

/// Drop bare `trace(...)` expression statements (reference
/// `NodeFactory.callExpression` with `omitTrace`: a bare-`trace` call —
/// member expression with null base and a `GetExpression(Identifier
/// "trace")` selector — becomes an empty statement). Only statement
/// position is rewritten; a `trace(...)` nested inside another expression
/// keeps its call.
pub(crate) fn strip_trace_statements(program: &mut ash_asc_parser::ast::Program) {
    use ash_asc_parser::ast::{Expr, ExprKind, PackageItem, Stmt, StmtKind};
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
            if let StmtKind::Expr(expr) = &stmt.kind
                && is_bare_trace(expr)
            {
                *stmt = Stmt::new(StmtKind::Empty);
            }
        }
    }
    fn strip_stmt(stmt: &mut Stmt) {
        match &mut stmt.kind {
            StmtKind::Block(stmts) => strip_block(stmts),
            StmtKind::Function(function) => {
                if let Some(body) = function.body.as_mut() {
                    strip_block(body);
                }
            }
            StmtKind::Class(class) => {
                for member in &mut class.members {
                    strip_stmt(member);
                }
            }
            StmtKind::If {
                then_branch,
                else_branch,
                ..
            } => {
                strip_stmt(then_branch);
                if let Some(other) = else_branch {
                    strip_stmt(other);
                }
            }
            StmtKind::While { body, .. }
            | StmtKind::With { body, .. }
            | StmtKind::Labeled { body, .. }
            | StmtKind::DoWhile { body, .. }
            | StmtKind::For { body, .. }
            | StmtKind::ForIn { body, .. } => {
                strip_stmt(body);
            }
            StmtKind::Switch { cases, .. } => {
                for case in cases {
                    strip_block(&mut case.body);
                }
            }
            StmtKind::Try {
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
            StmtKind::Expr(_)
            | StmtKind::Empty
            | StmtKind::Var(_)
            | StmtKind::Return { .. }
            | StmtKind::Break { .. }
            | StmtKind::Continue { .. }
            | StmtKind::Throw(_)
            | StmtKind::Import(_)
            | StmtKind::Include(_)
            | StmtKind::Interface(_)
            | StmtKind::UseNamespace { .. }
            | StmtKind::SuperCall { .. }
            | StmtKind::DefaultXmlNamespace(_)
            | StmtKind::NamespaceDef { .. }
            | StmtKind::UsePragma(_)
            | StmtKind::BinaryDef(_)
            | StmtKind::RawText(_)
            | StmtKind::Placeholder(_)
            | StmtKind::Comment(_)
            | StmtKind::Error(_) => {}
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
