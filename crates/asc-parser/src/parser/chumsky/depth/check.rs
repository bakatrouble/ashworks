//! The iterative depth walk entry (split from `depth`).

use super::{DepthNode, Stack, node_span, push_expr, push_sig, push_stmt, too_deep};
use crate::ast::{PackageItem, Program};
use crate::parser::PResult;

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
        if depth > super::super::tokens::MAX_AST_DEPTH {
            return Err(too_deep(node_span(&node, prog.span)));
        }
        let d = depth + 1;
        match node {
            DepthNode::T(t) => {
                for a in t.args() {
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
