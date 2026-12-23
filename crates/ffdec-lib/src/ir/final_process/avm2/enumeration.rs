// SPDX-License-Identifier: LGPL-3.0-or-later
//! Enumeration re-check and HasNext-if conversion of
//! `AVM2Graph.finalProcess` on the IR (D3;
//! split of `avm2/mod.rs` for the layout
//! gate).

use crate::graph::fast_hasher::FastHashSet;
use crate::ir::final_process::avm2::enumeration_direct::{
    DirectOutcome, DirectRewriteInputs, DirectRewriteOutputs, direct_next_parts,
    rewrite_direct_for_in,
};
use crate::ir::final_process::avm2::find::find_and_mark_next_stmt;
use crate::ir::final_process::avm2::{Avm2FinalCtx, strip_not_coerced};
use crate::ir::{Expr, ExprKind, ExprRef, Stmt};

/// Enumeration re-check segment (Java `finalProcess`
/// head): while-hasnext loops whose object chain became
/// a filtered check are skipped; the rest go through
/// `check_enumeration_loop` again.
pub(super) fn enumeration_recheck(list: &mut Vec<Stmt>, ctx: &mut Avm2FinalCtx<'_>) {
    let mut i = 0usize;
    while i < list.len() {
        let (hn_obj, hn_index, hn_addr) = {
            let Stmt::While { cond, .. } = &list[i] else {
                i += 1;
                continue;
            };
            if cond.len() != 1 {
                i += 1;
                continue;
            }
            let ExprKind::HasNext { obj, index } = &cond[0].kind else {
                i += 1;
                continue;
            };
            let (Some(obj), Some(index)) = (obj.clone(), index.clone()) else {
                i += 1;
                continue;
            };
            (obj, index, ctx.expr_addr(&cond[0]))
        };
        if is_filtered_chain(&hn_obj) {
            // Java `checkLoop` filtered branch: the loop
            // is consumed into a direct filter assignment.
            if let Some(next) = crate::ir::final_process::avm2::filter::try_convert_filtered(
                list, i, &hn_obj, &hn_index,
            ) {
                i = next;
                continue;
            }
            i += 1;
            continue;
        }
        let replacement = check_enumeration_loop_ir(list, i, &hn_obj, &hn_index, hn_addr, ctx);
        i += 1;
        let _ = replacement;
    }
}

/// Whether the not-coerced/through-register chain of
/// `obj` ends in a filtered check (Java
/// `getNotCoerced().getThroughRegister().getNotCoerced()`
/// instanceof FilteredCheck).
fn is_filtered_chain(obj: &ExprRef) -> bool {
    let stripped = strip_not_coerced(obj);
    let through = match &stripped.kind {
        ExprKind::Local {
            computed: Some(c), ..
        } => strip_not_coerced(c),
        _ => stripped,
    };
    matches!(through.kind, ExprKind::CheckFilter { .. })
}

/// Java `checkEnumerationLoop` over the IR list:
/// removes the direct next assignment (or marks a nested
/// next), scans backwards removing dead setlocals for
/// the obj/index registers, and rewrites the while as
/// for-in/for-each-in in place at its (shifted) index.
fn check_enumeration_loop_ir(
    list: &mut Vec<Stmt>,
    loop_index: usize,
    hn_obj: &ExprRef,
    hn_index: &ExprRef,
    hn_addr: i32,
    ctx: &mut Avm2FinalCtx<'_>,
) -> usize {
    let mut loop_index = loop_index;
    let (label, loop_id) = {
        let Stmt::While { label, loop_id, .. } = &list[loop_index] else {
            return loop_index;
        };
        (*label, *loop_id)
    };
    let mut body = {
        let Stmt::While { body, .. } = &mut list[loop_index] else {
            return loop_index;
        };
        std::mem::take(body)
    };
    let restore_body = |list: &mut Vec<Stmt>, idx: usize, body: Vec<Stmt>| {
        if let Stmt::While { body: slot, .. } = &mut list[idx] {
            *slot = body;
        }
    };
    if body.is_empty() {
        restore_body(list, loop_index, body);
        return loop_index;
    }
    match direct_next_parts(&mut body, hn_obj, hn_index) {
        DirectOutcome::Mismatch => {
            restore_body(list, loop_index, body);
            return loop_index;
        }
        DirectOutcome::Direct(parts) => {
            rewrite_direct_for_in(
                parts,
                &DirectRewriteInputs {
                    hn_obj,
                    hn_index,
                    label,
                    loop_id,
                    hn_addr,
                    body,
                },
                &mut DirectRewriteOutputs {
                    list,
                    loop_index: &mut loop_index,
                    ctx,
                },
            );
            return loop_index;
        }
        DirectOutcome::Visitor => {}
    }
    // Visitor branch: find next item nested in the first
    // command and mark its local_reg.
    let found = find_and_mark_next_stmt(&mut body[0], hn_obj, hn_index);
    match found {
        Some(is_value) => {
            let in_expr = Expr::new(ExprKind::Binary {
                op: crate::ir::BinOp::In,
                left: hn_index.clone(),
                right: hn_obj.clone(),
                coerce_left: None,
                coerce_right: None,
            });
            list[loop_index] = Stmt::ForIn {
                each: is_value,
                expr: in_expr,
                body,
                label,
                loop_id,
            };
        }
        None => restore_body(list, loop_index, body),
    }
    loop_index
}

/// The assignment statement itself as an expression
/// (Java `sti` fallback when no value is present).
pub(super) fn stmt_to_expr_clone(stmt: &Stmt) -> ExprRef {
    match stmt {
        Stmt::Expr(e) => e.clone(),
        Stmt::AssignLocal { reg, value, .. } => Expr::new(ExprKind::AssignLocal {
            reg: *reg,
            value: value.clone(),
            compound_op: None,
            compound_value: None,
            ty: None,
            hide_value: false,
            declared_ty: None,
        }),
        _ => Expr::new(ExprKind::Empty),
    }
}

/// Arguments for [`scan_dead_setlocals`].
pub(super) struct ScanDeadSetlocalsInputs<'a, 'b> {
    pub list: &'a mut Vec<Stmt>,
    pub loop_index: &'a mut usize,
    pub reg_index: i32,
    pub is_obj_side: bool,
    pub gti: &'a ExprRef,
    pub hn_addr: i32,
    pub collection: &'a mut Option<ExprRef>,
    pub ctx: &'a mut Avm2FinalCtx<'b>,
}

/// Backwards dead-setlocal scan (Java `scanReg`): removes
/// preceding setlocals for `reg_index` whose usages (minus
/// the has-next ip and the next item's own use) are empty.
pub(super) fn scan_dead_setlocals(args: ScanDeadSetlocalsInputs) {
    let ScanDeadSetlocalsInputs {
        list,
        loop_index,
        reg_index,
        is_obj_side,
        gti,
        hn_addr,
        collection,
        ctx,
    } = args;
    let hn_ip = ctx.adr2pos(hn_addr);
    let mut i = *loop_index;
    while i > 0 {
        i -= 1;
        let (set_reg, set_value, set_ip) = match &list[i] {
            Stmt::Expr(e) => match &e.kind {
                ExprKind::AssignLocal { reg, value, .. } => {
                    (*reg, value.clone(), ctx.adr2pos(ctx.expr_addr(e)))
                }
                _ => break,
            },
            Stmt::AssignLocal { reg, value, .. } => (*reg, value.clone(), -1),
            _ => break,
        };
        if set_reg == reg_index {
            let mut usages = ctx.usages_of(set_ip);
            usages.remove(&hn_ip);
            remove_next_usage(gti, reg_index, &mut usages, is_obj_side, ctx);
            if usages.is_empty() {
                list.remove(i);
                *loop_index -= 1;
                if is_obj_side {
                    *collection = set_value;
                }
            }
        }
    }
}

/// Removes the next item's usage of `reg_index` from
/// `usages`, for the scanned side only.
fn remove_next_usage(
    gti: &ExprRef,
    reg_index: i32,
    usages: &mut FastHashSet<i32>,
    is_obj_side: bool,
    ctx: &Avm2FinalCtx<'_>,
) {
    let ExprKind::Next { obj, index, .. } = &gti.kind else {
        return;
    };
    let side_expr = if is_obj_side { obj } else { index };
    if let ExprKind::Local { reg, .. } = &side_expr.kind
        && *reg == reg_index
    {
        let ip = ctx.adr2pos(ctx.expr_addr(side_expr));
        usages.remove(&ip);
    }
}
