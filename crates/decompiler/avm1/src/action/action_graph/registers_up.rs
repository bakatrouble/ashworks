// SPDX-License-Identifier: LGPL-3.0-or-later
//! `ActionGraph.makeDefineRegistersUp`: hoists
//! register declarations (`var locN = undefined;`)
//! above the containing statement and ensures the
//! `var` keyword lands on the first occurrence.
//! Step-7 flip onto IR statements: register identity
//! keys on the printed register name (the IR store
//! carries no register number).

use std::collections::HashSet;
use std::rc::Rc;

use ffdec_graph::ir::query::children;
use ffdec_graph::ir::{Expr, ExprKind, ExprRef, Lit, Stmt};
use ffdec_graph::print::print_state::is_block_stmt;

/// Makes define registers up (Java
/// `makeDefineRegistersUp`).
pub fn make_define_registers_up<S: std::hash::BuildHasher>(
    list: &mut Vec<Stmt>,
    defined_registers: &mut HashSet<String, S>,
) {
    let mut i: i64 = 0;
    while i >= 0 && i < i64::try_from(list.len()).unwrap_or(i64::MAX) {
        let index = usize::try_from(i).unwrap_or(0);
        if matches!(list[index], Stmt::Empty) {
            i += 1;
            continue;
        }
        let mut ri: i64 = i;
        make_register_defines_up(list, index, defined_registers, &mut ri);
        i = ri + 1;
    }
}

/// Rebuilds an `As2Store` expr with a new define flag.
fn with_define(expr: &ExprRef, define: bool) -> ExprRef {
    match &expr.kind {
        ExprKind::As2Store {
            name,
            temporary,
            hide_value,
            value,
            compound,
            compound_value,
            ..
        } => Expr::at(
            ExprKind::As2Store {
                name: name.clone(),
                define,
                temporary: *temporary,
                hide_value: *hide_value,
                value: value.clone(),
                compound: compound.clone(),
                compound_value: compound_value.clone(),
            },
            expr.line,
        ),
        _ => expr.clone(),
    }
}

/// The store-register name of an expression, if it is
/// a register store.
fn store_name(expr: &ExprRef) -> Option<Rc<str>> {
    match &expr.kind {
        ExprKind::As2Store { name, .. } => Some(name.clone()),
        _ => None,
    }
}

fn make_register_defines_up<S: std::hash::BuildHasher>(
    list: &mut Vec<Stmt>,
    index: usize,
    defined_registers: &mut HashSet<String, S>,
    ri: &mut i64,
) {
    mark_top_define(list, index, defined_registers);
    let mut seen: Vec<usize> = Vec::new();
    let root = list[index].clone();
    visit_register_define_stmt(&root, list, defined_registers, &mut seen, ri);
    hoist_block_defines(list, defined_registers, ri);
}

/// Marks the for-in header / top-level store define
/// of `list[index]`.
fn mark_top_define<S: std::hash::BuildHasher>(
    list: &mut [Stmt],
    index: usize,
    defined_registers: &mut HashSet<String, S>,
) {
    // For-in header variable (Java visitor special case).
    if let Stmt::As2ForIn {
        variable: Some(variable),
        ..
    } = &mut list[index]
        && let Some(name) = store_name(variable)
    {
        let define = defined_registers.insert(name.to_string());
        *variable = with_define(variable, define);
    }
    // Top-level store-register statement (Java pre-walk block).
    if let Stmt::Expr(expr) = &mut list[index]
        && let Some(name) = store_name(expr)
    {
        let define = !defined_registers.contains(name.as_ref());
        *expr = with_define(expr, define);
        defined_registers.insert(name.to_string());
    }
}

/// Hoists block defines of the statement at `ri`.
fn hoist_block_defines<S: std::hash::BuildHasher>(
    list: &mut Vec<Stmt>,
    defined_registers: &mut HashSet<String, S>,
    ri: &mut i64,
) {
    // Java holds `ti` by reference across insertions at `ri`;
    // insertions before it shift it right, so after the visit
    // it sits at the final `ri` position. Work on a clone
    // taken from there and write it back after the block
    // phase's own insertions (Java `ti instanceof Block`).
    let ti_pos = usize::try_from(*ri).unwrap_or(usize::MAX);
    if ti_pos >= list.len() || !is_block_stmt(&list[ti_pos]) {
        return;
    }
    let mut stmt = list[ti_pos].clone();
    let sub_count = stmt.subs().len();
    for sub_index in 0..sub_count {
        let mut sub = {
            let mut subs = stmt.subs_mut();
            std::mem::take(&mut *subs[sub_index])
        };
        make_define_registers_up(&mut sub, defined_registers);
        *stmt.subs_mut()[sub_index] = sub;
    }
    for sub_index in 0..sub_count {
        // Phase 1 (subs borrowed): reset define flags and
        // collect hoisted declarations + undefined removals.
        let mut insertions: Vec<Rc<str>> = Vec::new();
        let mut removals: Vec<usize> = Vec::new();
        {
            let mut subs = stmt.subs_mut();
            let sub_list = &mut *subs[sub_index];
            for (j_index, item) in sub_list.iter_mut().enumerate() {
                if let Stmt::Expr(expr) = item
                    && matches!(&expr.kind, ExprKind::As2Store { define: true, .. })
                {
                    let (name, remove) = match &expr.kind {
                        ExprKind::As2Store { name, value, .. } => {
                            let remove = matches!(
                                value.as_ref().map(|v| &v.kind),
                                Some(ExprKind::Lit(Lit::Undefined))
                            );
                            (name.clone(), remove)
                        }
                        _ => unreachable!("checked"),
                    };
                    *expr = with_define(expr, false);
                    insertions.push(name);
                    if remove {
                        removals.push(j_index);
                    }
                }
            }
        }
        // Phase 2 (outer list free): removals, then insertions.
        {
            let mut subs = stmt.subs_mut();
            let sub_list = &mut *subs[sub_index];
            for remove_at in removals.iter().rev() {
                if *remove_at < sub_list.len() {
                    sub_list.remove(*remove_at);
                }
            }
        }
        for name in insertions {
            list.insert(
                usize::try_from(*ri).unwrap_or(list.len()),
                undefined_define(name),
            );
            *ri += 1;
        }
    }
    let final_pos = usize::try_from(*ri).unwrap_or(ti_pos);
    if final_pos < list.len() {
        list[final_pos] = stmt;
    }
}
fn undefined_define(name: Rc<str>) -> Stmt {
    Stmt::Expr(Expr::new(ExprKind::As2Store {
        name,
        define: true,
        temporary: false,
        hide_value: false,
        value: Some(Expr::new(ExprKind::Lit(Lit::Undefined))),
        compound: None,
        compound_value: None,
    }))
}

/// Visitor walk (Java `visit` body): registers nested
/// defines and hoists declarations. Returns nothing;
/// insertions land in `list` at `ri`.
fn visit_register_define_stmt<S: std::hash::BuildHasher>(
    stmt: &Stmt,
    list: &mut Vec<Stmt>,
    defined_registers: &mut HashSet<String, S>,
    seen: &mut Vec<usize>,
    ri: &mut i64,
) {
    if is_block_stmt(stmt) {
        return;
    }
    for expr in stmt.direct_exprs() {
        visit_register_define_expr(&expr, list, defined_registers, seen, ri);
    }
    for sub in stmt.subs() {
        for child in sub {
            visit_register_define_stmt(child, list, defined_registers, seen, ri);
        }
    }
}

fn visit_register_define_expr<S: std::hash::BuildHasher>(
    expr: &ExprRef,
    list: &mut Vec<Stmt>,
    defined_registers: &mut HashSet<String, S>,
    seen: &mut Vec<usize>,
    ri: &mut i64,
) {
    let addr = Rc::as_ptr(expr).cast::<()>() as usize;
    if seen.contains(&addr) {
        return;
    }
    seen.push(addr);
    if let Some(name) = store_name(expr)
        && defined_registers.insert(name.to_string())
    {
        list.insert(
            usize::try_from(*ri).unwrap_or(list.len()),
            undefined_define(name),
        );
        *ri += 1;
    }
    if matches!(expr.kind, ExprKind::As2Function { .. }) {
        return;
    }
    for child in children(expr) {
        visit_register_define_expr(&child, list, defined_registers, seen, ri);
    }
}
