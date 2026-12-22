// SPDX-License-Identifier: LGPL-3.0-or-later
//! Enumeration re-check and HasNext-if conversion of
//! `AVM2Graph.finalProcess` on the IR (D3;
//! split of `final_process_avm2.rs` for the layout
//! gate).

use super::final_process_avm2::{
    Avm2FinalCtx, stmt_assign_object_full, stmt_assign_value, strip_not_coerced,
};
use super::final_process_avm2_equal::expr_value_equals;
use super::final_process_avm2_find::find_and_mark_next_stmt;
use super::{Expr, ExprKind, ExprRef, Stmt};
use crate::graph::fast_hasher::FastHashSet;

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
            if let Some(next) =
                super::final_process_avm2_filter::try_convert_filtered(list, i, &hn_obj, &hn_index)
            {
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
#[expect(
    clippy::too_many_lines,
    reason = "sequential phases over shared mutable state; splitting would thread the same locals through helpers"
)]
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
    // Direct-assignment branch.
    let temp_value = |stmt: &Stmt| -> Option<(i32, ExprRef)> {
        match stmt {
            Stmt::TempDecl { index, value, .. } => Some((*index, value.clone())),
            Stmt::TempAssign { index, value } => value.clone().map(|v| (*index, v)),
            _ => None,
        }
    };
    let direct = {
        let first_value = stmt_assign_value(&body[0])
            .map(|v| strip_not_coerced(&v))
            .or_else(|| temp_value(&body[0]).map(|(_, v)| strip_not_coerced(&v)));
        first_value.as_ref().and_then(|value| {
            if let ExprKind::Next {
                value: is_value,
                obj,
                index,
                ..
            } = &value.kind
            {
                Some((*is_value, obj.clone(), index.clone()))
            } else {
                None
            }
        })
    };
    if let Some((is_value, next_obj, next_index)) = direct {
        if !(expr_value_equals(&next_obj, hn_obj) && expr_value_equals(&next_index, hn_index)) {
            restore_body(list, loop_index, body);
            return loop_index;
        }
        // Temp-first shape (dup of the next value): the loop
        // variable is the following assignment of the same next
        // (or of the temp read); drop both assignments.
        let (gti, var_name) = if let Some((temp_index, temp_raw)) = temp_value(&body[0]) {
            let gti = strip_not_coerced(&temp_raw);
            let second = body.get(1);
            let second_next =
                second.and_then(|stmt| stmt_assign_value(stmt).map(|v| strip_not_coerced(&v)));
            let mut var_name: Option<ExprRef> = None;
            let mut drop_second = false;
            if let Some(second_value) = &second_next
                && let ExprKind::Next { obj, index, .. } = &second_value.kind
                && expr_value_equals(obj, hn_obj)
                && expr_value_equals(index, hn_index)
                && let Some(second_stmt) = second
            {
                var_name = Some(stmt_assign_object_full(second_stmt));
                drop_second = true;
            }
            if var_name.is_none()
                && let Some(second_value) = &second_next
                && let ExprKind::Temp { index, .. } = &second_value.kind
                && *index == temp_index
            {
                var_name = Some(second_value.clone());
                drop_second = true;
            }
            if drop_second {
                body.remove(1);
            }
            body.remove(0);
            let var_name = var_name.unwrap_or_else(|| {
                Expr::new(ExprKind::Temp {
                    index: temp_index,
                    value: None,
                    dup_src: false,
                    dup: false,
                    set: false,
                    declaration: false,
                })
            });
            (gti, var_name)
        } else {
            let sti = body.remove(0);
            let gti = stmt_assign_value(&sti)
                .map_or_else(|| stmt_to_expr_clone(&sti), |v| strip_not_coerced(&v));
            (gti, stmt_assign_object_full(&sti))
        };
        let mut collection: Option<ExprRef> = Some(hn_obj.clone());
        if let ExprKind::Local { reg, .. } = &hn_obj.kind {
            scan_dead_setlocals(ScanDeadSetlocalsArgs {
                list,
                loop_index: &mut loop_index,
                reg_index: *reg,
                is_obj_side: true,
                gti: &gti,
                hn_addr,
                collection: &mut collection,
                ctx,
            });
        }
        if let ExprKind::Local { reg, .. } = &hn_index.kind {
            scan_dead_setlocals(ScanDeadSetlocalsArgs {
                list,
                loop_index: &mut loop_index,
                reg_index: *reg,
                is_obj_side: false,
                gti: &gti,
                hn_addr,
                collection: &mut collection,
                ctx,
            });
        }
        let in_expr = Expr::new(ExprKind::Binary {
            op: super::BinOp::In,
            left: var_name,
            right: collection.unwrap_or_else(|| Expr::new(ExprKind::Empty)),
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
        return loop_index;
    }
    // Visitor branch: find next item nested in the first
    // command and mark its local_reg.
    let found = find_and_mark_next_stmt(&mut body[0], hn_obj, hn_index);
    match found {
        Some(is_value) => {
            let in_expr = Expr::new(ExprKind::Binary {
                op: super::BinOp::In,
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
fn stmt_to_expr_clone(stmt: &Stmt) -> ExprRef {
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
struct ScanDeadSetlocalsArgs<'a1, 'a2, 'a3, 'a4, 'a5, 'a6> {
    pub list: &'a1 mut Vec<Stmt>,
    pub loop_index: &'a2 mut usize,
    pub reg_index: i32,
    pub is_obj_side: bool,
    pub gti: &'a3 ExprRef,
    pub hn_addr: i32,
    pub collection: &'a4 mut Option<ExprRef>,
    pub ctx: &'a6 mut Avm2FinalCtx<'a5>,
}

/// Backwards dead-setlocal scan (Java `scanReg`): removes
/// preceding setlocals for `reg_index` whose usages (minus
/// the has-next ip and the next item's own use) are empty.
fn scan_dead_setlocals(args: ScanDeadSetlocalsArgs<'_, '_, '_, '_, '_, '_>) {
    let ScanDeadSetlocalsArgs {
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
