//! Iterative AST depth check (see `recover::MAX_AST_DEPTH`): bounds total
//! tree depth so recursive walkers and derived `Drop`/`Clone` cannot
//! overflow on adversarial left-deep or mixed nesting.

use super::{PResult, ParseError};
use crate::ast::{
    Expr, ExprKind, FunctionDef, InterfaceMember, PackageItem, Program, SelectorKind, Stmt,
    TypeExpression, VarDef, XmlPart,
};
use crate::lexer::Span;

/// One node on the iterative depth-walk stack.
enum DepthNode<'a> {
    S(&'a Stmt),
    E(&'a Expr),
    T(&'a TypeExpression),
    F(&'a FunctionDef),
}
type Stack<'a> = Vec<(DepthNode<'a>, u32)>;

fn too_deep(span: Span) -> ParseError {
    ParseError {
        offset: span.offset,
        line: span.line,
        column: span.column,
        message: "Syntax error: input nested too deeply.".to_string(),
    }
}

fn node_span(node: &DepthNode<'_>, fallback: Span) -> Span {
    match node {
        DepthNode::E(e) => e.span,
        DepthNode::T(t) => t.span,
        DepthNode::F(f) => f.span,
        DepthNode::S(_) => fallback,
    }
}

fn push_vardef<'a>(stack: &mut Stack<'a>, vd: &'a VarDef, d: u32) {
    for b in &vd.bindings {
        if let Some(ty) = &b.ty {
            stack.push((DepthNode::T(ty), d));
        }
        if let Some(init) = &b.init {
            stack.push((DepthNode::E(init), d));
        }
    }
}

fn push_sig<'a>(stack: &mut Stack<'a>, sig: &'a crate::ast::FunctionSig, d: u32) {
    for p in &sig.params {
        if let Some(ty) = &p.ty {
            stack.push((DepthNode::T(ty), d));
        }
        if let Some(def) = &p.default {
            stack.push((DepthNode::E(def), d));
        }
    }
    if let Some(rt) = &sig.return_type {
        stack.push((DepthNode::T(rt), d));
    }
}

fn push_qualified<'a>(stack: &mut Stack<'a>, q: &'a crate::ast::Qualified, d: u32) {
    if let Some(x) = &q.qualifier {
        stack.push((DepthNode::E(x), d));
    }
    if let Some(c) = &q.computed {
        stack.push((DepthNode::E(c), d));
    }
}

fn push_selector<'a>(stack: &mut Stack<'a>, s: &'a SelectorKind, d: u32) {
    match s {
        SelectorKind::Computed(e) => stack.push((DepthNode::E(e), d)),
        SelectorKind::Qualified(q) => push_qualified(stack, q, d),
        SelectorKind::Descendants(inner) => push_selector(stack, inner, d + 1),
        SelectorKind::Filter(conds) => {
            for c in conds {
                stack.push((DepthNode::E(c), d));
            }
        }
        SelectorKind::ApplyType(tys) => {
            for t in tys {
                stack.push((DepthNode::T(t), d));
            }
        }
        SelectorKind::Name(_) => {}
    }
}

fn push_expr<'a>(stack: &mut Stack<'a>, e: &'a Expr, d: u32) {
    use DepthNode::{E, F, T};
    macro_rules! push {
        ($node:expr_2021) => {
            stack.push(($node, d))
        };
    }
    match &e.kind {
        ExprKind::Xml { parts, .. } => {
            for part in parts {
                if let XmlPart::Expr(x) = part {
                    push!(E(x));
                }
            }
        }
        ExprKind::Vector { ty, items } => {
            push!(T(ty));
            for x in items {
                push!(E(x));
            }
        }
        ExprKind::Box(x) | ExprKind::ToObject(x) | ExprKind::Delete(x) | ExprKind::Void(x) => {
            push!(E(x));
        }
        ExprKind::Coerce { expr, .. } => push!(E(expr)),
        ExprKind::Iterator(it) => {
            push!(E(&it.object));
            push!(E(&it.index));
        }
        ExprKind::Array(xs) | ExprKind::Paren(xs) => {
            for x in xs {
                push!(E(x));
            }
        }
        ExprKind::Object(xs) => {
            for (_, x) in xs {
                push!(E(x));
            }
        }
        ExprKind::Function(f) => push!(F(f)),
        ExprKind::Member { base, selector } => {
            push!(E(base));
            push_selector(stack, &selector.kind, d);
        }
        ExprKind::Qualified(q) => push_qualified(stack, q, d),
        ExprKind::Call { callee, args } | ExprKind::New { callee, args } => {
            push!(E(callee));
            for a in args {
                push!(E(a));
            }
        }
        ExprKind::Assign { target, value, .. } => {
            push!(E(target));
            push!(E(value));
        }
        ExprKind::Binary { left, right, .. } => {
            push!(E(left));
            push!(E(right));
        }
        ExprKind::Unary { operand, .. } => push!(E(operand)),
        ExprKind::Conditional {
            cond,
            then_branch,
            else_branch,
        } => {
            push!(E(cond));
            push!(E(then_branch));
            push!(E(else_branch));
        }
        ExprKind::As { value, ty }
        | ExprKind::Is { value, ty }
        | ExprKind::InstanceOf { value, ty } => {
            push!(E(value));
            push!(T(ty));
        }
        ExprKind::Null
        | ExprKind::Bool(_)
        | ExprKind::Number(_)
        | ExprKind::Str(_)
        | ExprKind::Regex { .. }
        | ExprKind::Error(_)
        | ExprKind::Ident(_)
        | ExprKind::This
        | ExprKind::Super => {}
    }
}

fn push_if<'a>(
    stack: &mut Stack<'a>,
    cond: &'a Expr,
    then_branch: &'a Stmt,
    else_branch: Option<&'a Stmt>,
    d: u32,
) {
    stack.push((DepthNode::E(cond), d));
    stack.push((DepthNode::S(then_branch), d));
    if let Some(b) = else_branch {
        stack.push((DepthNode::S(b), d));
    }
}

fn push_for<'a>(
    stack: &mut Stack<'a>,
    init: Option<&'a crate::ast::ForInit>,
    cond: Option<&'a Expr>,
    step: Option<&'a Expr>,
    body: &'a Stmt,
    d: u32,
) {
    match init {
        Some(crate::ast::ForInit::Var(vd)) => push_vardef(stack, vd, d),
        Some(crate::ast::ForInit::Expr(e)) => stack.push((DepthNode::E(e), d)),
        None => {}
    }
    if let Some(e) = cond {
        stack.push((DepthNode::E(e), d));
    }
    if let Some(e) = step {
        stack.push((DepthNode::E(e), d));
    }
    stack.push((DepthNode::S(body), d));
}

fn push_switch<'a>(
    stack: &mut Stack<'a>,
    scrutinee: &'a Expr,
    cases: &'a [crate::ast::Case],
    d: u32,
) {
    stack.push((DepthNode::E(scrutinee), d));
    for c in cases {
        if let Some(v) = &c.value {
            stack.push((DepthNode::E(v), d));
        }
        for x in &c.body {
            stack.push((DepthNode::S(x), d));
        }
    }
}

fn push_try<'a>(
    stack: &mut Stack<'a>,
    body: &'a Stmt,
    catches: &'a [crate::ast::Catch],
    finally: Option<&'a Stmt>,
    d: u32,
) {
    stack.push((DepthNode::S(body), d));
    for c in catches {
        if let Some(ty) = &c.param.ty {
            stack.push((DepthNode::T(ty), d));
        }
        if let Some(def) = &c.param.default {
            stack.push((DepthNode::E(def), d));
        }
        stack.push((DepthNode::S(&c.body), d));
    }
    if let Some(b) = finally {
        stack.push((DepthNode::S(b), d));
    }
}

fn push_interface<'a>(stack: &mut Stack<'a>, id: &'a crate::ast::InterfaceDef, d: u32) {
    for t in &id.bases {
        stack.push((DepthNode::T(t), d));
    }
    for m in &id.members {
        match m {
            InterfaceMember::Method { sig, .. } => push_sig(stack, sig, d),
            InterfaceMember::Init(xs) => {
                for x in xs {
                    stack.push((DepthNode::S(x), d));
                }
            }
        }
    }
}

fn push_stmt<'a>(stack: &mut Stack<'a>, s: &'a Stmt, d: u32) {
    use DepthNode::{E, F, S, T};
    macro_rules! push {
        ($node:expr_2021) => {
            stack.push(($node, d))
        };
    }
    match s {
        Stmt::Block(xs) => {
            for x in xs {
                push!(S(x));
            }
        }
        Stmt::Expr(e)
        | Stmt::Return { expr: Some(e), .. }
        | Stmt::Throw(e)
        | Stmt::DefaultXmlNamespace(e) => {
            push!(E(e));
        }
        Stmt::Var(vd) => push_vardef(stack, vd, d),
        Stmt::Function(f) => push!(F(f)),
        Stmt::Class(c) => {
            if let Some(b) = &c.base {
                push!(T(b));
            }
            for t in &c.interfaces {
                push!(T(t));
            }
            for m in &c.members {
                push!(S(m));
            }
        }
        Stmt::Interface(id) => push_interface(stack, id, d),
        Stmt::If {
            cond,
            then_branch,
            else_branch,
        } => push_if(stack, cond, then_branch, else_branch.as_deref(), d),
        Stmt::While { cond, body } | Stmt::DoWhile { body, cond } => {
            push!(E(cond));
            push!(S(body));
        }
        Stmt::For {
            init,
            cond,
            step,
            body,
        } => push_for(stack, init.as_ref(), cond.as_ref(), step.as_ref(), body, d),
        Stmt::ForIn {
            binding,
            target,
            body,
            ..
        } => {
            match binding {
                crate::ast::ForInBinding::Var(vd) => push_vardef(stack, vd, d),
                crate::ast::ForInBinding::Expr(e) => push!(E(e)),
            }
            push!(E(target));
            push!(S(body));
        }
        Stmt::Switch { scrutinee, cases } => push_switch(stack, scrutinee, cases, d),
        Stmt::Try {
            body,
            catches,
            finally,
        } => push_try(stack, body, catches, finally.as_deref(), d),
        Stmt::Labeled { body, .. } => push!(S(body)),
        Stmt::SuperCall { args, .. } => {
            for a in args {
                push!(E(a));
            }
        }
        Stmt::With { target, body } => {
            push!(E(target));
            push!(S(body));
        }
        Stmt::NamespaceDef { value, .. } => {
            if let Some(e) = value {
                push!(E(e));
            }
        }
        Stmt::Empty
        | Stmt::Return { expr: None, .. }
        | Stmt::Break { .. }
        | Stmt::Continue { .. }
        | Stmt::Import(_)
        | Stmt::Include(_)
        | Stmt::UseNamespace { .. }
        | Stmt::UsePragma(_)
        | Stmt::BinaryDef(_)
        | Stmt::Error(_) => {}
    }
}

pub(crate) fn check_ast_depth(prog: &Program) -> PResult<()> {
    let mut stack: Stack<'_> = Vec::new();
    for pkg in &prog.packages {
        for item in &pkg.items {
            if let PackageItem::Stmt(s) = item {
                stack.push((DepthNode::S(s), 1));
            }
        }
    }
    for s in &prog.statements {
        stack.push((DepthNode::S(s), 1));
    }
    while let Some((node, depth)) = stack.pop() {
        if depth > super::recover::MAX_AST_DEPTH {
            return Err(too_deep(node_span(&node, prog.span)));
        }
        let d = depth + 1;
        match node {
            DepthNode::T(t) => {
                for a in &t.args {
                    stack.push((DepthNode::T(a), d));
                }
            }
            DepthNode::F(f) => {
                push_sig(&mut stack, &f.sig, d);
                if let Some(body) = &f.body {
                    for s in body {
                        stack.push((DepthNode::S(s), d));
                    }
                }
            }
            DepthNode::E(e) => push_expr(&mut stack, e, d),
            DepthNode::S(s) => push_stmt(&mut stack, s, d),
        }
    }
    Ok(())
}
