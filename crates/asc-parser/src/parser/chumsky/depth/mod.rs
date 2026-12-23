//! Iterative AST depth check (see `tokens::MAX_AST_DEPTH`): bounds total
//! tree depth so recursive walkers and derived `Drop`/`Clone` cannot
//! overflow on adversarial left-deep or mixed nesting.

use crate::ast::{
    Expr, ExprKind, FunctionDef, InterfaceMember, ObjectKey, SelectorKind, Stmt, StmtKind, TypeRef,
    VarDef,
};
use crate::diag::AscCode;
use crate::lexer::Span;
use crate::parser::ParseError;

/// One node on the iterative depth-walk stack.
enum DepthNode<'a> {
    S(&'a Stmt),
    E(&'a Expr),
    T(&'a TypeRef),
    F(&'a FunctionDef),
}
type Stack<'a> = Vec<(DepthNode<'a>, u32)>;

fn too_deep(span: Span) -> ParseError {
    ParseError {
        offset: span.offset,
        line: span.line,
        column: span.column,
        message: "Syntax error: input nested too deeply.".to_string(),
        code: AscCode::Uncoded,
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
        SelectorKind::Descendants(inner) | SelectorKind::NullCond(inner) => {
            push_selector(stack, inner, d + 1);
        }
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
        ExprKind::Xml { root, .. } => {
            for hole in root.holes() {
                let x: &Expr = hole;
                push!(E(x));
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
            for (key, x) in xs {
                if let ObjectKey::Computed { expr, .. } = key {
                    push!(E(expr));
                }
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
        ExprKind::PseudoCall { args, .. } => {
            for a in args {
                push!(E(a));
            }
        }
        ExprKind::Null
        | ExprKind::Bool(_)
        | ExprKind::Number(_)
        | ExprKind::Str(_)
        | ExprKind::Regex { .. }
        | ExprKind::Error(_)
        | ExprKind::Undefined
        | ExprKind::NaN
        | ExprKind::DecimalNaN
        | ExprKind::Decimal(_)
        | ExprKind::RawText(_)
        | ExprKind::Placeholder(_)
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
    match &s.kind {
        StmtKind::Block(xs) => {
            for x in xs {
                push!(S(x));
            }
        }
        StmtKind::Expr(e)
        | StmtKind::Return { expr: Some(e), .. }
        | StmtKind::Throw(e)
        | StmtKind::DefaultXmlNamespace(e) => {
            push!(E(e));
        }
        StmtKind::Var(vd) => push_vardef(stack, vd, d),
        StmtKind::Function(f) => push!(F(f)),
        StmtKind::Class(c) => {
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
        StmtKind::Interface(id) => push_interface(stack, id, d),
        StmtKind::If {
            cond,
            then_branch,
            else_branch,
        } => push_if(stack, cond, then_branch, else_branch.as_deref(), d),
        StmtKind::While { cond, body } | StmtKind::DoWhile { body, cond } => {
            push!(E(cond));
            push!(S(body));
        }
        StmtKind::For {
            init,
            cond,
            step,
            body,
        } => push_for(stack, init.as_ref(), cond.as_ref(), step.as_ref(), body, d),
        StmtKind::ForIn {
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
        StmtKind::Switch { scrutinee, cases } => push_switch(stack, scrutinee, cases, d),
        StmtKind::Try {
            body,
            catches,
            finally,
        } => push_try(stack, body, catches, finally.as_deref(), d),
        StmtKind::Labeled { body, .. } => push!(S(body)),
        StmtKind::SuperCall { args, .. } => {
            for a in args {
                push!(E(a));
            }
        }
        StmtKind::With { target, body } => {
            push!(E(target));
            push!(S(body));
        }
        StmtKind::NamespaceDef { value, .. } => {
            if let Some(e) = value {
                push!(E(e));
            }
        }
        StmtKind::Empty
        | StmtKind::Return { expr: None, .. }
        | StmtKind::Break { .. }
        | StmtKind::Continue { .. }
        | StmtKind::Import(_)
        | StmtKind::Include(_)
        | StmtKind::UseNamespace { .. }
        | StmtKind::UsePragma(_)
        | StmtKind::BinaryDef(_)
        | StmtKind::RawText(_)
        | StmtKind::Placeholder(_)
        | StmtKind::Comment(_)
        | StmtKind::Error(_) => {}
    }
}

mod check;

pub(crate) use check::check_ast_depth;
