//! Structural AS3 walkers behind [`super::unit_dependencies`]:
//! class/interface bodies (Else phase) and function/var bodies in
//! either phase. See the parent module for the Java rule.

use super::{Ctx, VECTOR_QNAME, inherit_dep, push, qualify, type_dep};
use DependencyKind::{Expression, Inheritance, Signature};
use ash_as3::dependencies::{Dependency, DependencyKind};
use ash_asc_parser::ast as A;

pub(super) fn var_deps(var: &A::VarDef, ctx: &Ctx, out: &mut Vec<Dependency>) {
    for binding in &var.bindings {
        if let Some(ty) = &binding.ty {
            type_dep(ty, ctx, Signature, out);
        }
        if let Some(init) = &binding.init {
            walk_expr(init, ctx, out);
        }
    }
}

pub(super) fn function_deps(function: &A::FunctionDef, ctx: &Ctx, out: &mut Vec<Dependency>) {
    // Signature types flush to `ce_unresolved` (`s`)
    // (FlowAnalyzer.java:2368-2371); the argument defaults evaluated
    // after it (2424) are not walked (see module note).
    for param in &function.sig.params {
        if let Some(ty) = &param.ty {
            type_dep(ty, ctx, Signature, out);
        }
    }
    if let Some(ret) = &function.sig.return_type {
        type_dep(ret, ctx, Signature, out);
    }
    for stmt in function.body.iter().flatten() {
        walk_stmt(stmt, ctx, out);
    }
}

/// Structural expression walk: value-position identifiers resolve
/// through imports; `new T` contributes `T` (same-package included).
pub(super) fn walk_expr(expr: &A::Expr, ctx: &Ctx, out: &mut Vec<Dependency>) {
    match &expr.kind {
        A::ExprKind::Ident(name) => {
            if let Some(qname) = qualify(name, ctx, false) {
                push(out, qname, Expression);
            }
        }
        A::ExprKind::Member { base, selector } => {
            walk_expr(base, ctx, out);
            walk_selector(&selector.kind, ctx, out);
        }
        A::ExprKind::New { callee, args } => {
            if let Some(name) = name_of(callee)
                && let Some(qname) = qualify(&name, ctx, true)
            {
                push(out, qname, Expression);
            }
            walk_expr(callee, ctx, out);
            for arg in args {
                walk_expr(arg, ctx, out);
            }
        }
        A::ExprKind::Call { callee, args } => {
            walk_expr(callee, ctx, out);
            for arg in args {
                walk_expr(arg, ctx, out);
            }
        }
        A::ExprKind::Array(items) | A::ExprKind::Paren(items) => {
            for item in items {
                walk_expr(item, ctx, out);
            }
        }
        A::ExprKind::Object(fields) => {
            for (_, value) in fields {
                walk_expr(value, ctx, out);
            }
        }
        A::ExprKind::Assign { target, value, .. } => {
            walk_expr(target, ctx, out);
            walk_expr(value, ctx, out);
        }
        A::ExprKind::Binary { left, right, .. } => {
            walk_expr(left, ctx, out);
            walk_expr(right, ctx, out);
        }
        A::ExprKind::Unary { operand, .. }
        | A::ExprKind::Delete(operand)
        | A::ExprKind::Void(operand)
        | A::ExprKind::Box(operand)
        | A::ExprKind::ToObject(operand) => walk_expr(operand, ctx, out),
        A::ExprKind::Conditional {
            cond,
            then_branch,
            else_branch,
        } => {
            walk_expr(cond, ctx, out);
            walk_expr(then_branch, ctx, out);
            walk_expr(else_branch, ctx, out);
        }
        A::ExprKind::Coerce { expr: inner, .. } => walk_expr(inner, ctx, out),
        A::ExprKind::Vector { ty, items } => {
            type_dep(ty, ctx, Signature, out);
            for item in items {
                walk_expr(item, ctx, out);
            }
        }
        A::ExprKind::As { value, ty }
        | A::ExprKind::Is { value, ty }
        | A::ExprKind::InstanceOf { value, ty } => {
            // The operand type is evaluated as an expression; its
            // unresolved refs flush to `rt`, not `ce`.
            walk_expr(value, ctx, out);
            type_dep(ty, ctx, Expression, out);
        }
        A::ExprKind::Function(f) => function_deps(f, ctx, out),
        A::ExprKind::Qualified(q) => walk_qualified(q, ctx, out),
        A::ExprKind::Xml { parts, .. } => {
            for part in parts {
                if let A::XmlPart::Expr(inner) = part {
                    walk_expr(inner, ctx, out);
                }
            }
        }
        _ => {}
    }
}

fn walk_selector(kind: &A::SelectorKind, ctx: &Ctx, out: &mut Vec<Dependency>) {
    match kind {
        A::SelectorKind::Computed(inner) => walk_expr(inner, ctx, out),
        A::SelectorKind::ApplyType(args) => {
            push(out, VECTOR_QNAME.to_string(), Expression);
            for arg in args {
                type_dep(arg, ctx, Expression, out);
            }
        }
        A::SelectorKind::Filter(items) => {
            for item in items {
                walk_expr(item, ctx, out);
            }
        }
        A::SelectorKind::Descendants(inner) => {
            if let A::SelectorKind::Computed(e) = inner.as_ref() {
                walk_expr(e, ctx, out);
            }
        }
        A::SelectorKind::Qualified(q) => walk_qualified(q, ctx, out),
        A::SelectorKind::Name(_) => {}
    }
}

fn walk_qualified(q: &A::Qualified, ctx: &Ctx, out: &mut Vec<Dependency>) {
    if let Some(qualifier) = &q.qualifier {
        walk_expr(qualifier, ctx, out);
    }
    if let Some(computed) = &q.computed {
        walk_expr(computed, ctx, out);
    }
}

fn walk_stmt(stmt: &A::Stmt, ctx: &Ctx, out: &mut Vec<Dependency>) {
    match &stmt.kind {
        A::StmtKind::Expr(expr)
        | A::StmtKind::Throw(expr)
        | A::StmtKind::Return {
            expr: Some(expr), ..
        }
        | A::StmtKind::DefaultXmlNamespace(expr)
        | A::StmtKind::NamespaceDef {
            value: Some(expr), ..
        } => walk_expr(expr, ctx, out),
        A::StmtKind::SuperCall { args, .. } => {
            for arg in args {
                walk_expr(arg, ctx, out);
            }
        }
        A::StmtKind::Block(stmts) => {
            for stmt in stmts {
                walk_stmt(stmt, ctx, out);
            }
        }
        A::StmtKind::If {
            cond,
            then_branch,
            else_branch,
        } => {
            walk_expr(cond, ctx, out);
            walk_stmt(then_branch, ctx, out);
            if let Some(otherwise) = else_branch {
                walk_stmt(otherwise, ctx, out);
            }
        }
        A::StmtKind::While { cond, body } => {
            walk_expr(cond, ctx, out);
            walk_stmt(body, ctx, out);
        }
        A::StmtKind::DoWhile { body, cond } => {
            walk_stmt(body, ctx, out);
            walk_expr(cond, ctx, out);
        }
        A::StmtKind::For {
            init,
            cond,
            step,
            body,
        } => {
            match init {
                Some(A::ForInit::Var(var)) => var_deps(var, ctx, out),
                Some(A::ForInit::Expr(expr)) => walk_expr(expr, ctx, out),
                None => {}
            }
            if let Some(cond) = cond {
                walk_expr(cond, ctx, out);
            }
            if let Some(step) = step {
                walk_expr(step, ctx, out);
            }
            walk_stmt(body, ctx, out);
        }
        A::StmtKind::ForIn {
            binding,
            target,
            body,
            ..
        } => {
            match binding {
                A::ForInBinding::Var(var) => var_deps(var, ctx, out),
                A::ForInBinding::Expr(expr) => walk_expr(expr, ctx, out),
            }
            walk_expr(target, ctx, out);
            walk_stmt(body, ctx, out);
        }
        A::StmtKind::Switch { scrutinee, cases } => {
            walk_expr(scrutinee, ctx, out);
            for case in cases {
                if let Some(value) = &case.value {
                    walk_expr(value, ctx, out);
                }
                for stmt in &case.body {
                    walk_stmt(stmt, ctx, out);
                }
            }
        }
        A::StmtKind::Try {
            body,
            catches,
            finally,
        } => walk_try(body, catches, finally.as_deref(), ctx, out),
        A::StmtKind::Var(var) => var_deps(var, ctx, out),
        A::StmtKind::Function(function) => function_deps(function, ctx, out),
        A::StmtKind::Labeled { body, .. } => walk_stmt(body, ctx, out),
        A::StmtKind::With { target, body } => {
            walk_expr(target, ctx, out);
            walk_stmt(body, ctx, out);
        }
        _ => {}
    }
}

fn walk_try(
    body: &A::Stmt,
    catches: &[A::Catch],
    finally: Option<&A::Stmt>,
    ctx: &Ctx,
    out: &mut Vec<Dependency>,
) {
    walk_stmt(body, ctx, out);
    for catch in catches {
        if let Some(ty) = &catch.param.ty {
            // Double evaluation: `rt` (e) then body/ce (s)
            // (FlowAnalyzer.java:2103-2133).
            type_dep(ty, ctx, Expression, out);
            type_dep(ty, ctx, Signature, out);
        }
        walk_stmt(&catch.body, ctx, out);
    }
    if let Some(fin) = finally {
        walk_stmt(fin, ctx, out);
    }
}

/// Simple dotted name of an `Ident`/`Member` chain (`Security`,
/// `flash.display.Sprite`), else `None`.
fn name_of(expr: &A::Expr) -> Option<String> {
    match &expr.kind {
        A::ExprKind::Ident(name) => Some(name.to_string()),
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

pub(super) fn class_deps(class: &A::ClassDef, ctx: &Ctx, out: &mut Vec<Dependency>) {
    if class.name.is_empty() {
        return;
    }
    let ctx = &ctx.body();
    match &class.base {
        Some(base) => inherit_dep(base, ctx, out),
        None => push(out, "Object".to_string(), Inheritance),
    }
    for interface in &class.interfaces {
        inherit_dep(interface, ctx, out);
    }
    for member in &class.members {
        match &member.kind {
            A::StmtKind::Var(var) => var_deps(var, ctx, out),
            A::StmtKind::Function(function) => function_deps(function, ctx, out),
            _other => walk_stmt(member, ctx, out),
        }
    }
}

pub(super) fn interface_deps(iface: &A::InterfaceDef, ctx: &Ctx, out: &mut Vec<Dependency>) {
    // InterfaceDefinitionNode extends ClassDefinitionNode; its
    // extends list lands in `interfaces` with no baseclass, so
    // `Object` is always recorded (InheritanceEvaluator.java:246-331).
    let ctx = &ctx.body();
    push(out, "Object".to_string(), Inheritance);
    for base in &iface.bases {
        inherit_dep(base, ctx, out);
    }
    for member in &iface.members {
        match member {
            A::InterfaceMember::Method { sig, .. } => {
                for param in &sig.params {
                    if let Some(ty) = &param.ty {
                        type_dep(ty, ctx, Signature, out);
                    }
                }
                if let Some(ret) = &sig.return_type {
                    type_dep(ret, ctx, Signature, out);
                }
            }
            A::InterfaceMember::Init(stmts) => {
                for stmt in stmts {
                    walk_stmt(stmt, ctx, out);
                }
            }
        }
    }
}
