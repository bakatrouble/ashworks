//! Call-site collection for signature help: walk statements
//! and nested expressions for `Call`/`New` sites enclosing a
//! cursor (see `super`).

use ash_asc_parser::ast::{
    Expr, ExprKind, ForInBinding, ForInit, Program, SelectorKind, Stmt, StmtKind,
};

use super::super::child_stmts;
use super::CallSite;

/// Every call/`new` site whose span contains `cursor` at or
/// after the callee end, in walk order.
pub(super) fn collect_calls<'a>(program: &'a Program, cursor: usize, out: &mut Vec<CallSite<'a>>) {
    for package in &program.packages {
        for item in &package.items {
            if let ash_asc_parser::ast::PackageItem::Stmt(stmt) = item {
                walk_stmt(stmt, cursor, out);
            }
        }
    }
    for stmt in &program.statements {
        walk_stmt(stmt, cursor, out);
    }
}

fn walk_stmt<'a>(stmt: &'a Stmt, cursor: usize, out: &mut Vec<CallSite<'a>>) {
    for expr in stmt_exprs(stmt) {
        walk_expr(expr, cursor, out);
    }
    for child in child_stmts(stmt) {
        walk_stmt(child, cursor, out);
    }
}

/// Expressions attached directly to `stmt` (nested statement
/// lists are walked separately via `child_stmts`).
fn stmt_exprs<'a>(stmt: &'a Stmt) -> Vec<&'a Expr> {
    let mut out = Vec::new();
    let mut push_var = |v: &'a ash_asc_parser::ast::VarDef| {
        out.extend(v.bindings.iter().filter_map(|b| b.init.as_ref()));
    };
    match &stmt.kind {
        StmtKind::Expr(expr) | StmtKind::Throw(expr) | StmtKind::DefaultXmlNamespace(expr) => {
            out.push(expr);
        }
        StmtKind::Var(v) => push_var(v),
        StmtKind::Function(f) => {
            out.extend(f.sig.params.iter().filter_map(|p| p.default.as_ref()));
        }
        StmtKind::If { cond, .. }
        | StmtKind::While { cond, .. }
        | StmtKind::DoWhile { cond, .. } => {
            out.push(cond);
        }
        StmtKind::For {
            init, cond, step, ..
        } => {
            match init {
                Some(ForInit::Var(v)) => push_var(v),
                Some(ForInit::Expr(e)) => out.push(e),
                None => {}
            }
            out.extend(cond.iter());
            out.extend(step.iter());
        }
        StmtKind::ForIn {
            binding, target, ..
        } => {
            match binding {
                ForInBinding::Var(v) => push_var(v),
                ForInBinding::Expr(e) => out.push(e),
            }
            out.push(target);
        }
        StmtKind::Switch { scrutinee, cases } => {
            out.push(scrutinee);
            out.extend(cases.iter().filter_map(|case| case.value.as_ref()));
        }
        StmtKind::Return { expr, .. } => out.extend(expr.iter()),
        StmtKind::With { target, .. } => out.push(target),
        StmtKind::SuperCall { args, .. } => out.extend(args.iter()),
        StmtKind::NamespaceDef { value, .. } => out.extend(value.iter()),
        _ => {}
    }
    out
}

fn walk_expr<'a>(expr: &'a Expr, cursor: usize, out: &mut Vec<CallSite<'a>>) {
    match &expr.kind {
        ExprKind::Call { callee, args } | ExprKind::New { callee, args } => {
            if expr.span.offset <= cursor
                && cursor <= expr.span.end()
                && callee.span.end() <= cursor
            {
                out.push(CallSite {
                    callee,
                    args: args.iter().map(|arg| arg.span).collect(),
                    is_new: matches!(expr.kind, ExprKind::New { .. }),
                    len: expr.span.len,
                });
            }
            walk_expr(callee, cursor, out);
            for arg in args {
                walk_expr(arg, cursor, out);
            }
        }
        ExprKind::Function(f) => {
            for param in &f.sig.params {
                if let Some(default) = &param.default {
                    walk_expr(default, cursor, out);
                }
            }
            if let Some(body) = &f.body {
                for stmt in body {
                    walk_stmt(stmt, cursor, out);
                }
            }
        }
        _ => walk_children(expr, cursor, out),
    }
}

/// Child expressions of every non-call expression shape.
fn walk_children<'a>(expr: &'a Expr, cursor: usize, out: &mut Vec<CallSite<'a>>) {
    match &expr.kind {
        ExprKind::Member { base, selector } => {
            walk_expr(base, cursor, out);
            walk_selector(&selector.kind, cursor, out);
        }
        ExprKind::Qualified(q) => {
            if let Some(qualifier) = &q.qualifier {
                walk_expr(qualifier, cursor, out);
            }
            if let Some(computed) = &q.computed {
                walk_expr(computed, cursor, out);
            }
        }
        ExprKind::Binary { left, right, .. } => {
            walk_expr(left, cursor, out);
            walk_expr(right, cursor, out);
        }
        ExprKind::Assign { target, value, .. } => {
            walk_expr(target, cursor, out);
            walk_expr(value, cursor, out);
        }
        ExprKind::As { value, .. }
        | ExprKind::Is { value, .. }
        | ExprKind::InstanceOf { value, .. }
        | ExprKind::Unary { operand: value, .. }
        | ExprKind::Delete(value)
        | ExprKind::Void(value)
        | ExprKind::Box(value)
        | ExprKind::Coerce { expr: value, .. }
        | ExprKind::ToObject(value) => walk_expr(value, cursor, out),
        ExprKind::Paren(inner) | ExprKind::Array(inner) => {
            for e in inner {
                walk_expr(e, cursor, out);
            }
        }
        ExprKind::Object(fields) => {
            for (_, value) in fields {
                walk_expr(value, cursor, out);
            }
        }
        ExprKind::Vector { items, .. } => {
            for e in items {
                walk_expr(e, cursor, out);
            }
        }
        ExprKind::Xml { parts, .. } => {
            for part in parts {
                if let ash_asc_parser::ast::XmlPart::Expr(e) = part {
                    walk_expr(e, cursor, out);
                }
            }
        }
        ExprKind::Iterator(iter) => {
            walk_expr(&iter.object, cursor, out);
            walk_expr(&iter.index, cursor, out);
        }
        _ => {}
    }
}

fn walk_selector<'a>(selector: &'a SelectorKind, cursor: usize, out: &mut Vec<CallSite<'a>>) {
    match selector {
        SelectorKind::Computed(e) => walk_expr(e, cursor, out),
        SelectorKind::Qualified(q) => {
            if let Some(qualifier) = &q.qualifier {
                walk_expr(qualifier, cursor, out);
            }
            if let Some(computed) = &q.computed {
                walk_expr(computed, cursor, out);
            }
        }
        SelectorKind::Descendants(inner) => walk_selector(inner, cursor, out),
        SelectorKind::Filter(exprs) => {
            for e in exprs {
                walk_expr(e, cursor, out);
            }
        }
        SelectorKind::Name(_) | SelectorKind::ApplyType(_) => {}
    }
}
