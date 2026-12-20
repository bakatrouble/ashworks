//! `vars-on-top` , mirroring
//! `VariablesOnTopRule`: a recursive walk of the scoped
//! body where every variable reached after a non-variable
//! node is flagged, with the `after` state threading out of
//! nested scopes exactly as Royale's return-value
//! threading does (a nested function/block sets it for
//! everything that follows, including its own body).

use crate::lint::{Diagnostic, LintOptions, RuleId};
use crate::lint_checks::push_diag;
use crate::lint_suppress::Suppressions;
use ash_asc_parser::ast::{
    Expr, ExprKind, ForInBinding, ForInit, FunctionDef, InterfaceMember, SelectorKind, Stmt,
    StmtKind, VarBinding, XmlPart,
};

/// `vars-on-top` over one definition's body statements.
pub(crate) fn check_vars_on_top(
    opts: &LintOptions,
    out: &mut Vec<Diagnostic>,
    suppressions: &Suppressions,
    body: &[Stmt],
) {
    let mut after = false;
    vars_stmts(opts, out, suppressions, body, &mut after);
}

fn flag_var(
    opts: &LintOptions,
    out: &mut Vec<Diagnostic>,
    suppressions: &Suppressions,
    binding: &VarBinding,
) {
    push_diag(
        opts,
        out,
        suppressions,
        RuleId::VarsOnTop,
        binding.span,
        binding.span.offset,
        format!(
            "Variable name '{}' must be declared at the top of this function",
            binding.name
        ),
    );
}

fn vars_stmts(
    opts: &LintOptions,
    out: &mut Vec<Diagnostic>,
    suppressions: &Suppressions,
    stmts: &[Stmt],
    after: &mut bool,
) {
    for stmt in stmts {
        vars_stmt(opts, out, suppressions, stmt, after);
    }
}

fn vars_stmt(
    opts: &LintOptions,
    out: &mut Vec<Diagnostic>,
    suppressions: &Suppressions,
    stmt: &Stmt,
    after: &mut bool,
) {
    match &stmt.kind {
        StmtKind::Var(def) => {
            if *after {
                for binding in &def.bindings {
                    flag_var(opts, out, suppressions, binding);
                }
            }
            for binding in &def.bindings {
                if let Some(init) = &binding.init {
                    vars_expr(opts, out, suppressions, init, after);
                }
            }
        }
        StmtKind::Function(def) => {
            *after = true;
            vars_function(opts, out, suppressions, def, after);
        }
        StmtKind::Block(stmts) => {
            *after = true;
            vars_stmts(opts, out, suppressions, stmts, after);
        }
        StmtKind::For { .. }
        | StmtKind::ForIn { .. }
        | StmtKind::While { .. }
        | StmtKind::DoWhile { .. }
        | StmtKind::Switch { .. }
        | StmtKind::Try { .. } => {
            *after = true;
            vars_stmt_loops(opts, out, suppressions, stmt, after);
        }
        _ => {
            *after = true;
            vars_stmt_simple(opts, out, suppressions, stmt, after);
        }
    }
}

fn vars_stmt_loops(
    opts: &LintOptions,
    out: &mut Vec<Diagnostic>,
    suppressions: &Suppressions,
    stmt: &Stmt,
    after: &mut bool,
) {
    match &stmt.kind {
        StmtKind::While { cond, body } | StmtKind::DoWhile { body, cond } => {
            vars_expr(opts, out, suppressions, cond, after);
            vars_stmt(opts, out, suppressions, body, after);
        }
        StmtKind::For {
            init,
            cond,
            step,
            body,
        } => {
            match init {
                Some(ForInit::Var(def)) => {
                    for binding in &def.bindings {
                        flag_var(opts, out, suppressions, binding);
                        if let Some(init) = &binding.init {
                            vars_expr(opts, out, suppressions, init, after);
                        }
                    }
                }
                Some(ForInit::Expr(expr)) => vars_expr(opts, out, suppressions, expr, after),
                None => {}
            }
            if let Some(cond) = cond {
                vars_expr(opts, out, suppressions, cond, after);
            }
            if let Some(step) = step {
                vars_expr(opts, out, suppressions, step, after);
            }
            vars_stmt(opts, out, suppressions, body, after);
        }
        StmtKind::ForIn {
            binding,
            target,
            body,
            ..
        } => {
            match binding {
                ForInBinding::Var(def) => {
                    for binding in &def.bindings {
                        flag_var(opts, out, suppressions, binding);
                    }
                }
                ForInBinding::Expr(expr) => vars_expr(opts, out, suppressions, expr, after),
            }
            vars_expr(opts, out, suppressions, target, after);
            vars_stmt(opts, out, suppressions, body, after);
        }
        StmtKind::Switch { scrutinee, cases } => {
            vars_expr(opts, out, suppressions, scrutinee, after);
            for case in cases {
                if let Some(value) = &case.value {
                    vars_expr(opts, out, suppressions, value, after);
                }
                vars_stmts(opts, out, suppressions, &case.body, after);
            }
        }
        StmtKind::Try {
            body,
            catches,
            finally,
        } => {
            vars_stmt(opts, out, suppressions, body, after);
            for catch in catches {
                if let Some(default) = &catch.param.default {
                    vars_expr(opts, out, suppressions, default, after);
                }
                vars_stmt(opts, out, suppressions, &catch.body, after);
            }
            if let Some(finally) = finally {
                vars_stmt(opts, out, suppressions, finally, after);
            }
        }
        _ => {}
    }
}

fn vars_stmt_simple(
    opts: &LintOptions,
    out: &mut Vec<Diagnostic>,
    suppressions: &Suppressions,
    stmt: &Stmt,
    after: &mut bool,
) {
    match &stmt.kind {
        StmtKind::If {
            cond,
            then_branch,
            else_branch,
        } => {
            vars_expr(opts, out, suppressions, cond, after);
            vars_stmt(opts, out, suppressions, then_branch, after);
            if let Some(else_branch) = else_branch {
                vars_stmt(opts, out, suppressions, else_branch, after);
            }
        }
        StmtKind::Class(def) => vars_stmts(opts, out, suppressions, &def.members, after),
        StmtKind::Interface(def) => {
            for member in &def.members {
                if let InterfaceMember::Init(stmts) = member {
                    vars_stmts(opts, out, suppressions, stmts, after);
                }
            }
        }
        StmtKind::Expr(expr)
        | StmtKind::Throw(expr)
        | StmtKind::DefaultXmlNamespace(expr)
        | StmtKind::Return {
            expr: Some(expr), ..
        } => {
            vars_expr(opts, out, suppressions, expr, after);
        }
        StmtKind::Labeled { body, .. } => vars_stmt(opts, out, suppressions, body, after),
        StmtKind::SuperCall { args, .. } => {
            for arg in args {
                vars_expr(opts, out, suppressions, arg, after);
            }
        }
        StmtKind::With { target, body } => {
            vars_expr(opts, out, suppressions, target, after);
            vars_stmt(opts, out, suppressions, body, after);
        }
        StmtKind::NamespaceDef {
            value: Some(value), ..
        } => {
            vars_expr(opts, out, suppressions, value, after);
        }
        _ => {}
    }
}

fn vars_function(
    opts: &LintOptions,
    out: &mut Vec<Diagnostic>,
    suppressions: &Suppressions,
    def: &FunctionDef,
    after: &mut bool,
) {
    for param in &def.sig.params {
        if let Some(default) = &param.default {
            vars_expr(opts, out, suppressions, default, after);
        }
    }
    if let Some(body) = &def.body {
        vars_stmts(opts, out, suppressions, body, after);
    }
}

fn vars_expr(
    opts: &LintOptions,
    out: &mut Vec<Diagnostic>,
    suppressions: &Suppressions,
    expr: &Expr,
    after: &mut bool,
) {
    match &expr.kind {
        ExprKind::Function(def) => {
            *after = true;
            vars_function(opts, out, suppressions, def, after);
        }
        ExprKind::Xml { parts, .. } => {
            for part in parts {
                if let XmlPart::Expr(inner) = part {
                    vars_expr(opts, out, suppressions, inner, after);
                }
            }
        }
        ExprKind::Vector { items, .. } | ExprKind::Array(items) | ExprKind::Paren(items) => {
            for item in items {
                vars_expr(opts, out, suppressions, item, after);
            }
        }
        ExprKind::Box(inner)
        | ExprKind::ToObject(inner)
        | ExprKind::Delete(inner)
        | ExprKind::Void(inner)
        | ExprKind::Coerce { expr: inner, .. } => vars_expr(opts, out, suppressions, inner, after),
        ExprKind::Iterator(iter) => {
            vars_expr(opts, out, suppressions, &iter.object, after);
            vars_expr(opts, out, suppressions, &iter.index, after);
        }
        ExprKind::Object(fields) => {
            for (_, value) in fields {
                vars_expr(opts, out, suppressions, value, after);
            }
        }
        ExprKind::Member { base, selector } => {
            vars_expr(opts, out, suppressions, base, after);
            vars_selector_kind(opts, out, suppressions, &selector.kind, after);
        }
        ExprKind::Qualified(q) => {
            if let Some(qualifier) = &q.qualifier {
                vars_expr(opts, out, suppressions, qualifier, after);
            }
            if let Some(computed) = &q.computed {
                vars_expr(opts, out, suppressions, computed, after);
            }
        }
        ExprKind::Call { callee, args } | ExprKind::New { callee, args } => {
            vars_expr(opts, out, suppressions, callee, after);
            for arg in args {
                vars_expr(opts, out, suppressions, arg, after);
            }
        }
        ExprKind::Assign { target, value, .. } => {
            vars_expr(opts, out, suppressions, target, after);
            vars_expr(opts, out, suppressions, value, after);
        }
        ExprKind::Binary { left, right, .. } => {
            vars_expr(opts, out, suppressions, left, after);
            vars_expr(opts, out, suppressions, right, after);
        }
        ExprKind::Unary { operand, .. } => vars_expr(opts, out, suppressions, operand, after),
        ExprKind::Conditional {
            cond,
            then_branch,
            else_branch,
        } => {
            vars_expr(opts, out, suppressions, cond, after);
            vars_expr(opts, out, suppressions, then_branch, after);
            vars_expr(opts, out, suppressions, else_branch, after);
        }
        ExprKind::As { value, .. }
        | ExprKind::Is { value, .. }
        | ExprKind::InstanceOf { value, .. } => {
            vars_expr(opts, out, suppressions, value, after);
        }
        ExprKind::Null
        | ExprKind::Bool(_)
        | ExprKind::Number(_)
        | ExprKind::Str(_)
        | ExprKind::Regex { .. }
        | ExprKind::Ident(_)
        | ExprKind::Undefined
        | ExprKind::NaN
        | ExprKind::DecimalNaN
        | ExprKind::Decimal(_)
        | ExprKind::RawText(_)
        | ExprKind::This
        | ExprKind::Super
        | ExprKind::Error(_) => {}
        ExprKind::PseudoCall { args, .. } => {
            for arg in args {
                vars_expr(opts, out, suppressions, arg, after);
            }
        }
    }
}

fn vars_selector_kind(
    opts: &LintOptions,
    out: &mut Vec<Diagnostic>,
    suppressions: &Suppressions,
    kind: &SelectorKind,
    after: &mut bool,
) {
    match kind {
        SelectorKind::Computed(expr) => vars_expr(opts, out, suppressions, expr, after),
        SelectorKind::Qualified(q) => {
            if let Some(qualifier) = &q.qualifier {
                vars_expr(opts, out, suppressions, qualifier, after);
            }
            if let Some(computed) = &q.computed {
                vars_expr(opts, out, suppressions, computed, after);
            }
        }
        SelectorKind::Descendants(inner) => {
            vars_selector_kind(opts, out, suppressions, inner, after);
        }
        SelectorKind::Filter(exprs) => {
            for expr in exprs {
                vars_expr(opts, out, suppressions, expr, after);
            }
        }
        SelectorKind::Name(_) | SelectorKind::ApplyType(_) => {}
    }
}
