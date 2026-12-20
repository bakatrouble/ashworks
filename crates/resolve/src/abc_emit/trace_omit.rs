//! Authored `OmitTraceActions` stripping for XFL timeline
//! units (document + symbol timeline classes): replace a
//! bare statement `trace(...)` call with an empty statement
//! only where the call is provably the global builtin.
//!
//! The reference parser drops bare `trace` calls by name
//! alone (`NodeFactory.java:273-285`), with no resolution;
//! authored publish omission here is narrower: stripping
//! is disabled for a whole function subtree that contains
//! any `trace` binding (var/const/param/function/catch/
//! for-binding), any nested type definition (unknown
//! member/inheritance resolution), an assignment to or
//! increment of `trace`, or a blocking import; disabled
//! class-wide when a timeline trait (script function, var
//! slot, instance slot) is named `trace` or a wildcard /
//! `trace` import exists. `with` bodies and value-position
//! calls are never rewritten. When stripping ran, callers
//! emit with the name-based emitter omission off so every
//! preserved call (member, shadowed, value-position)
//! survives byte-for-byte.

use ash_asc_parser::ast as A;

use super::EmitOptions;
use super::trace_blocks::{class_level_blocks, function_blocks};
use ash_asc_parser::ast::StmtKind;

pub(crate) fn prepare_timeline_program(
    program: &mut A::Program,
    opts: &EmitOptions,
) -> EmitOptions {
    let mut effective = opts.clone();
    if !opts.omit_trace_authored || !opts.omit_trace_statements || opts.debug {
        return effective;
    }
    strip_proven(program);
    effective.omit_trace_statements = false;
    effective
}

/// Mirror of the emitter's bare-trace shape
/// (`ash_abc_emit::emitter::statements::is_bare_trace_call`, crate
/// private there): call whose callee is the plain `trace`
/// identifier.
fn is_bare_trace(e: &A::Expr) -> bool {
    matches!(
        &e.kind,
        A::ExprKind::Call { callee, .. }
            if matches!(&callee.kind, A::ExprKind::Ident(name) if name == "trace")
    )
}

fn strip_proven(program: &mut A::Program) {
    if class_level_blocks(program) {
        return;
    }
    for stmt in &mut program.statements {
        strip_stmt(stmt, false);
    }
    for package in &mut program.packages {
        for item in &mut package.items {
            if let A::PackageItem::Stmt(stmt) = item {
                match &mut stmt.as_mut().kind {
                    A::StmtKind::Class(class) => {
                        for member in &mut class.members {
                            strip_stmt(member, false);
                        }
                    }
                    _other => strip_stmt(stmt, false),
                }
            }
        }
    }
}

fn strip_function(function: &mut A::FunctionDef, in_with: bool) {
    if in_with || function_blocks(function) {
        return;
    }
    for param in &mut function.sig.params {
        if let Some(default) = param.default.as_mut() {
            strip_expr(default, false);
        }
    }
    if let Some(body) = function.body.as_mut() {
        for stmt in body {
            strip_stmt(stmt, false);
        }
    }
}

fn strip_stmt(stmt: &mut A::Stmt, in_with: bool) {
    if !in_with
        && let A::StmtKind::Expr(e) = &stmt.kind
        && is_bare_trace(e)
    {
        *stmt = A::Stmt::new(StmtKind::Empty);
        return;
    }
    match &mut stmt.kind {
        A::StmtKind::Block(stmts) => {
            for inner in stmts {
                strip_stmt(inner, in_with);
            }
        }
        A::StmtKind::Var(var) => {
            for binding in &mut var.bindings {
                if let Some(init) = binding.init.as_mut() {
                    strip_expr(init, in_with);
                }
            }
        }
        A::StmtKind::Function(function) => strip_function(function, in_with),
        A::StmtKind::If {
            cond,
            then_branch,
            else_branch,
        } => {
            strip_expr(cond, in_with);
            strip_stmt(then_branch, in_with);
            if let Some(other) = else_branch.as_mut() {
                strip_stmt(other, in_with);
            }
        }
        A::StmtKind::While { cond, body } | A::StmtKind::DoWhile { cond, body } => {
            strip_expr(cond, in_with);
            strip_stmt(body, in_with);
        }
        A::StmtKind::For { .. }
        | A::StmtKind::ForIn { .. }
        | A::StmtKind::Switch { .. }
        | A::StmtKind::Try { .. } => strip_control(stmt, in_with),
        A::StmtKind::Return { expr, .. } => {
            if let Some(e) = expr.as_mut() {
                strip_expr(e, in_with);
            }
        }
        A::StmtKind::Expr(e) | A::StmtKind::Throw(e) | A::StmtKind::DefaultXmlNamespace(e) => {
            strip_expr(e, in_with);
        }
        A::StmtKind::Labeled { body, .. } => strip_stmt(body, in_with),
        A::StmtKind::SuperCall { args, .. } => {
            for arg in args {
                strip_expr(arg, in_with);
            }
        }
        A::StmtKind::With { target, body } => {
            strip_expr(target, true);
            strip_stmt(body, true);
        }
        A::StmtKind::NamespaceDef { value, .. } => {
            if let Some(e) = value.as_mut() {
                strip_expr(e, in_with);
            }
        }
        // Script-defined types keep everything inside them;
        // includes block stripping in the scan (see
        // `trace_blocks`), so they never owe a rewrite here.
        A::StmtKind::Class(_)
        | A::StmtKind::Interface(_)
        | A::StmtKind::Empty
        | A::StmtKind::Break { .. }
        | A::StmtKind::Continue { .. }
        | A::StmtKind::Import(_)
        | A::StmtKind::Include(_)
        | A::StmtKind::UseNamespace { .. }
        | A::StmtKind::UsePragma(_)
        | A::StmtKind::BinaryDef(_)
        | A::StmtKind::RawText(_)
        | A::StmtKind::Comment(_)
        | A::StmtKind::Error(_) => {}
    }
}

/// Loop/switch/try statements (split from `strip_stmt`
/// for the line budget; same `in_with` propagation).
fn strip_control(stmt: &mut A::Stmt, in_with: bool) {
    match &mut stmt.kind {
        A::StmtKind::For {
            init,
            cond,
            step,
            body,
        } => {
            match init {
                Some(A::ForInit::Var(var)) => {
                    for binding in &mut var.bindings {
                        if let Some(e) = binding.init.as_mut() {
                            strip_expr(e, in_with);
                        }
                    }
                }
                Some(A::ForInit::Expr(e)) => strip_expr(e, in_with),
                None => {}
            }
            if let Some(e) = cond.as_mut() {
                strip_expr(e, in_with);
            }
            if let Some(e) = step.as_mut() {
                strip_expr(e, in_with);
            }
            strip_stmt(body, in_with);
        }
        A::StmtKind::ForIn {
            binding,
            target,
            body,
            ..
        } => {
            match binding {
                A::ForInBinding::Var(var) => {
                    for b in &mut var.bindings {
                        if let Some(e) = b.init.as_mut() {
                            strip_expr(e, in_with);
                        }
                    }
                }
                A::ForInBinding::Expr(e) => strip_expr(e, in_with),
            }
            strip_expr(target, in_with);
            strip_stmt(body, in_with);
        }
        A::StmtKind::Switch { .. } | A::StmtKind::Try { .. } => strip_switch_try(stmt, in_with),
        _ => {}
    }
}

fn strip_switch_try(stmt: &mut A::Stmt, in_with: bool) {
    match &mut stmt.kind {
        A::StmtKind::Switch { scrutinee, cases } => {
            strip_expr(scrutinee, in_with);
            for case in cases {
                if let Some(value) = case.value.as_mut() {
                    strip_expr(value, in_with);
                }
                for inner in &mut case.body {
                    strip_stmt(inner, in_with);
                }
            }
        }
        A::StmtKind::Try {
            body,
            catches,
            finally,
        } => {
            strip_stmt(body, in_with);
            for catch in catches {
                if let Some(default) = catch.param.default.as_mut() {
                    strip_expr(default, in_with);
                }
                strip_stmt(&mut catch.body, in_with);
            }
            if let Some(finally) = finally.as_mut() {
                strip_stmt(finally, in_with);
            }
        }
        _ => {}
    }
}

fn strip_selector(selector: &mut A::SelectorKind) {
    match selector {
        A::SelectorKind::Computed(e) => strip_expr(e, false),
        A::SelectorKind::Qualified(q) => {
            if let Some(qualifier) = q.qualifier.as_mut() {
                strip_expr(qualifier, false);
            }
            if let Some(computed) = q.computed.as_mut() {
                strip_expr(computed, false);
            }
        }
        A::SelectorKind::Descendants(inner) => strip_selector(inner),
        A::SelectorKind::Filter(conds) => {
            for cond in conds {
                strip_expr(cond, false);
            }
        }
        A::SelectorKind::Name(_) | A::SelectorKind::ApplyType(_) => {}
    }
}

fn strip_expr(expr: &mut A::Expr, in_with: bool) {
    if in_with {
        return;
    }
    match &mut expr.kind {
        A::ExprKind::Xml { parts, .. } => {
            for part in parts {
                if let A::XmlPart::Expr(e) = part {
                    strip_expr(e, false);
                }
            }
        }
        A::ExprKind::Vector { items, .. }
        | A::ExprKind::Array(items)
        | A::ExprKind::Paren(items) => {
            for item in items {
                strip_expr(item, false);
            }
        }
        A::ExprKind::Box(inner)
        | A::ExprKind::ToObject(inner)
        | A::ExprKind::Void(inner)
        | A::ExprKind::Delete(inner)
        | A::ExprKind::Coerce { expr: inner, .. }
        | A::ExprKind::Unary { operand: inner, .. }
        | A::ExprKind::As { value: inner, .. }
        | A::ExprKind::Is { value: inner, .. }
        | A::ExprKind::InstanceOf { value: inner, .. } => strip_expr(inner, false),
        A::ExprKind::Iterator(iterator) => {
            strip_expr(&mut iterator.object, false);
            strip_expr(&mut iterator.index, false);
        }
        A::ExprKind::Object(fields) => {
            for (_, value) in fields {
                strip_expr(value, false);
            }
        }
        A::ExprKind::Function(function) => strip_function(function, false),
        A::ExprKind::Member { base, selector } => {
            strip_expr(base, false);
            strip_selector(&mut selector.kind);
        }
        A::ExprKind::Qualified(q) => {
            if let Some(qualifier) = q.qualifier.as_mut() {
                strip_expr(qualifier, false);
            }
            if let Some(computed) = q.computed.as_mut() {
                strip_expr(computed, false);
            }
        }
        A::ExprKind::Call { callee, args } | A::ExprKind::New { callee, args } => {
            strip_expr(callee, false);
            for arg in args {
                strip_expr(arg, false);
            }
        }
        A::ExprKind::Assign { target, value, .. } => {
            strip_expr(target, false);
            strip_expr(value, false);
        }
        A::ExprKind::Binary { left, right, .. } => {
            strip_expr(left, false);
            strip_expr(right, false);
        }
        A::ExprKind::Conditional {
            cond,
            then_branch,
            else_branch,
        } => {
            strip_expr(cond, false);
            strip_expr(then_branch, false);
            strip_expr(else_branch, false);
        }
        A::ExprKind::Null
        | A::ExprKind::Bool(_)
        | A::ExprKind::Number(_)
        | A::ExprKind::Str(_)
        | A::ExprKind::Regex { .. }
        | A::ExprKind::Error(_)
        | A::ExprKind::Undefined
        | A::ExprKind::NaN
        | A::ExprKind::DecimalNaN
        | A::ExprKind::Decimal(_)
        | A::ExprKind::RawText(_)
        | A::ExprKind::Ident(_)
        | A::ExprKind::This
        | A::ExprKind::Super => {}
        A::ExprKind::PseudoCall { args, .. } => {
            for arg in args {
                strip_expr(arg, false);
            }
        }
    }
}
