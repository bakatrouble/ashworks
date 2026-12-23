// SPDX-License-Identifier: LGPL-3.0-or-later
//! Bottom-setlocals hoisting segment of
//! `AVM2Graph.finalProcess` on the IR (D3;
//! split of `avm2/cleanup.rs` for the
//! layout limit).

use std::collections::HashSet;

use crate::graph::ir::final_process::avm2::equal::expr_value_equals;
use crate::graph::ir::final_process::avm2::{Avm2FinalCtx, stmt_assign_value, strip_not_coerced};
use crate::graph::ir::final_process::is_loop_stmt;
use crate::graph::ir::{ExprKind, ExprRef, Stmt};

// ---- Bottom-setlocals hoisting ----

/// Parent-stack entry for the no-block walks.
#[derive(Clone)]
enum NbParent {
    Stmt(Stmt),
    Expr(ExprRef),
}

/// Parent stack of the no-block walks (grows and
/// shrinks during the walk).
struct ParentStack(Vec<NbParent>);

impl std::ops::Deref for ParentStack {
    type Target = Vec<NbParent>;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl std::ops::DerefMut for ParentStack {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

/// A no-block-walk node.
#[derive(Clone, Copy)]
enum NbNode<'a> {
    Stmt,
    Expr(&'a ExprRef),
}

/// Walks a statement's no-block children (Java
/// `visitRecursivelyNoBlock` from the item: children
/// only, root on the parent stack bottom).
fn walk_nb_stmt_children(
    stmt: &Stmt,
    stack: &mut ParentStack,
    visit: &mut dyn FnMut(NbNode<'_>, &mut ParentStack),
) {
    for e in stmt.no_block_exprs() {
        walk_nb_expr(&e, stack, visit);
    }
    if stmt.descends_no_block(crate::graph::ir::Dialect::As3) {
        for sub in stmt.subs() {
            for s in sub {
                visit(NbNode::Stmt, stack);
                stack.push(NbParent::Stmt(s.clone()));
                walk_nb_stmt_children(s, stack, visit);
                stack.pop();
            }
        }
    }
}

/// Root entry (Java `visitRecursivelyNoBlock` on the
/// item itself): the root item is never visited, only
/// its children. For `Stmt::Expr` the wrapped
/// expression IS the root item, so descent skips it;
/// other statement forms own their direct expressions
/// as children, which are visited as usual.
fn walk_nb_stmt_root(
    stmt: &Stmt,
    stack: &mut ParentStack,
    visit: &mut dyn FnMut(NbNode<'_>, &mut ParentStack),
) {
    if let Stmt::Expr(e) = stmt {
        descend_nb_expr(e, stack, visit);
    } else {
        walk_nb_stmt_children(stmt, stack, visit);
    }
}

/// Descends into an expression's children without
/// visiting the expression itself (Java root entry;
/// the caller keeps the root on the parent stack).
fn descend_nb_expr(
    expr: &ExprRef,
    stack: &mut ParentStack,
    visit: &mut dyn FnMut(NbNode<'_>, &mut ParentStack),
) {
    match &expr.kind {
        ExprKind::Local { .. }
        | ExprKind::Temp {
            set: false,
            dup_src: false,
            ..
        } => {}
        ExprKind::As2Function { body, .. } => {
            for s in body {
                visit(NbNode::Stmt, stack);
                stack.push(NbParent::Stmt(s.clone()));
                walk_nb_stmt_children(s, stack, visit);
                stack.pop();
            }
        }
        _ => {
            for child in super::super::super::query::children(expr) {
                walk_nb_expr(&child, stack, visit);
            }
        }
    }
}

fn walk_nb_expr(
    expr: &ExprRef,
    stack: &mut ParentStack,
    visit: &mut dyn FnMut(NbNode<'_>, &mut ParentStack),
) {
    visit(NbNode::Expr(expr), stack);
    stack.push(NbParent::Expr(expr.clone()));
    descend_nb_expr(expr, stack, visit);
    stack.pop();
}

/// Source address of an assign-local expression node.
fn assign_local_addr(node: NbNode<'_>, ctx: &Avm2FinalCtx<'_>) -> Option<i64> {
    match node {
        NbNode::Expr(e) => match &e.kind {
            ExprKind::AssignLocal { .. } => {
                let addr = ctx.expr_addr(e);
                (addr >= 0).then_some(i64::from(addr))
            }
            _ => None,
        },
        NbNode::Stmt => None,
    }
}

/// Bottom setlocals under the right sides of && / ||
/// inside `item` (Java first visitor pass).
fn ignored_bottom_addrs(item: &Stmt, bottom: &[usize], ctx: &Avm2FinalCtx<'_>) -> HashSet<i64> {
    let mut ignored: HashSet<i64> = HashSet::new();
    let mut stack = ParentStack(vec![NbParent::Stmt(item.clone())]);
    walk_nb_stmt_root(item, &mut stack, &mut |node, stack| {
        let NbNode::Expr(e) = node else {
            return;
        };
        let right = match &e.kind {
            ExprKind::Binary {
                op: crate::graph::ir::BinOp::And | crate::graph::ir::BinOp::Or,
                right,
                ..
            } => right.clone(),
            _ => return,
        };
        descend_nb_expr(&right, stack, &mut |node2, _stack2| {
            if let Some(addr) = assign_local_addr(node2, ctx)
                && usize::try_from(addr).is_ok_and(|u| bottom.contains(&u))
            {
                ignored.insert(addr);
            }
        });
    });
    ignored
}

/// Java `finalProcess` bottom-setlocals segment.
pub(super) fn final_process_bottom_setlocals(list: &mut Vec<Stmt>, ctx: &mut Avm2FinalCtx<'_>) {
    if ctx.data.avm2_bottom_set_locals.is_empty() {
        return;
    }
    let mut i = 0usize;
    while i < list.len() {
        if is_loop_stmt(&list[i]) {
            i += 1;
            continue;
        }
        let bottom_snapshot = ctx.data.avm2_bottom_set_locals.clone();
        let ignored = ignored_bottom_addrs(&list[i], &bottom_snapshot, ctx);
        let mut found: Vec<(i64, Stmt)> = Vec::new();
        let mut stack = ParentStack(vec![NbParent::Stmt(list[i].clone())]);
        walk_nb_stmt_root(&list[i], &mut stack, &mut |node, stack| {
            hoist_visit(node, stack, &bottom_snapshot, ctx, &mut found);
        });
        let found: Vec<(i64, Stmt)> = found
            .into_iter()
            .filter(|(addr, _)| !ignored.contains(addr))
            .collect();
        for (addr, inserted) in found {
            list.insert(i, inserted);
            i += 1;
            if let Some(pos) = ctx
                .data
                .avm2_bottom_set_locals
                .iter()
                .position(|key| usize::try_from(addr).is_ok_and(|u| *key == u))
            {
                ctx.data.avm2_bottom_set_locals.remove(pos);
            }
        }
        i += 1;
    }
}

/// Main hoisting visitor (Java second visitor).
fn hoist_visit(
    node: NbNode<'_>,
    stack: &mut ParentStack,
    bottom: &[usize],
    ctx: &Avm2FinalCtx<'_>,
    found: &mut Vec<(i64, Stmt)>,
) {
    let NbNode::Expr(e) = node else {
        return;
    };
    let ExprKind::AssignLocal {
        reg,
        value,
        compound_op,
        compound_value,
        ty,
        ..
    } = &e.kind
    else {
        return;
    };
    let addr = ctx.expr_addr(e);
    if !usize::try_from(addr).is_ok_and(|u| bottom.contains(&u)) {
        return;
    }
    if stack.is_empty() {
        return;
    }
    let mut s = stack.len() - 1;
    let parent_is_wrap = matches!(
        stack[s],
        NbParent::Expr(ref p) if matches!(p.kind, ExprKind::Coerce { .. } | ExprKind::Convert { .. })
    );
    if parent_is_wrap {
        if s == 0 {
            return;
        }
        s -= 1;
    }
    let should_move = !is_chained_parent(&stack[s], e);
    if should_move {
        found.insert(
            0,
            (
                i64::from(addr),
                Stmt::AssignLocal {
                    reg: *reg,
                    value: value.clone(),
                    compound_op: compound_op.clone(),
                    compound_value: compound_value.clone(),
                    ty: ty.clone(),
                    hide_value: true,
                    declared: false,
                },
            ),
        );
    }
}

/// Whether `parent` is a set-type whose not-coerced value
/// is structurally the item itself (Java chained
/// assignment identity check, structural here).
fn is_chained_parent(parent: &NbParent, item: &ExprRef) -> bool {
    let parent_value: Option<ExprRef> = match parent {
        NbParent::Stmt(stmt) => stmt_assign_value(stmt),
        NbParent::Expr(e) => match &e.kind {
            ExprKind::AssignLocal { value, .. } | ExprKind::Assign { value, .. } => value.clone(),
            _ => None,
        },
    };
    parent_value.is_some_and(|v| expr_value_equals(&strip_not_coerced(&v), item))
}

/// Bottom-setlocals hoisting over an expression list
/// (legacy cond/init/step sublists): hoisted clones are
/// inserted as assign-local expressions before the
/// containing expression.
pub(super) fn bottom_setlocals_exprs(list: &mut Vec<ExprRef>, ctx: &mut Avm2FinalCtx<'_>) {
    if ctx.data.avm2_bottom_set_locals.is_empty() {
        return;
    }
    let mut i = 0usize;
    while i < list.len() {
        let bottom_snapshot = ctx.data.avm2_bottom_set_locals.clone();
        let ignored = ignored_bottom_addrs_expr(&list[i], &bottom_snapshot, ctx);
        let mut found: Vec<(i64, Stmt)> = Vec::new();
        let mut stack = ParentStack(vec![NbParent::Expr(list[i].clone())]);
        descend_nb_expr(&list[i], &mut stack, &mut |node, stack| {
            hoist_visit(node, stack, &bottom_snapshot, ctx, &mut found);
        });
        let found: Vec<(i64, Stmt)> = found
            .into_iter()
            .filter(|(addr, _)| !ignored.contains(addr))
            .collect();
        for (addr, inserted) in found {
            list.insert(i, HoistedStmt(inserted).into_expr());
            i += 1;
            if let Some(pos) = ctx
                .data
                .avm2_bottom_set_locals
                .iter()
                .position(|key| usize::try_from(addr).is_ok_and(|u| *key == u))
            {
                ctx.data.avm2_bottom_set_locals.remove(pos);
            }
        }
        i += 1;
    }
}

/// AssignLocal stmt wrapper converting a hoisted stmt
/// clone back to expression form for expr lists.
struct HoistedStmt(Stmt);

impl HoistedStmt {
    fn into_expr(self) -> ExprRef {
        match self.0 {
            Stmt::AssignLocal {
                reg,
                value,
                compound_op,
                compound_value,
                ty,
                hide_value,
                ..
            } => crate::graph::ir::Expr::new(ExprKind::AssignLocal {
                reg,
                value,
                compound_op,
                compound_value,
                ty,
                hide_value,
                declared_ty: None,
            }),
            _ => crate::graph::ir::Expr::new(ExprKind::Empty),
        }
    }
}

/// Bottom setlocals under && / || right sides of one
/// expression (Java first visitor pass, expr form).
fn ignored_bottom_addrs_expr(
    item: &ExprRef,
    bottom: &[usize],
    ctx: &Avm2FinalCtx<'_>,
) -> HashSet<i64> {
    let mut ignored: HashSet<i64> = HashSet::new();
    let mut stack = ParentStack(vec![NbParent::Expr(item.clone())]);
    descend_nb_expr(item, &mut stack, &mut |node, stack| {
        let NbNode::Expr(e) = node else {
            return;
        };
        let right = match &e.kind {
            ExprKind::Binary {
                op: crate::graph::ir::BinOp::And | crate::graph::ir::BinOp::Or,
                right,
                ..
            } => right.clone(),
            _ => return,
        };
        descend_nb_expr(&right, stack, &mut |node2, _stack2| {
            if let Some(addr) = assign_local_addr(node2, ctx)
                && usize::try_from(addr).is_ok_and(|u| bottom.contains(&u))
            {
                ignored.insert(addr);
            }
        });
    });
    ignored
}
