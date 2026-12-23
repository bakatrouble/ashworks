// SPDX-License-Identifier: LGPL-3.0-or-later
//! Direct-next enumeration rewrite (split of
//! `avm2/enumeration` for the layout limit).

use crate::graph::ir::final_process::avm2::enumeration::{
    ScanDeadSetlocalsInputs, scan_dead_setlocals, stmt_to_expr_clone,
};
use crate::graph::ir::final_process::avm2::equal::expr_value_equals;
use crate::graph::ir::final_process::avm2::{
    Avm2FinalCtx, stmt_assign_object_full, stmt_assign_value, strip_not_coerced,
};
use crate::graph::ir::{Expr, ExprKind, ExprRef, Stmt};

/// Direct-next parts of an enumeration loop body.
pub(super) struct DirectParts {
    is_value: bool,
    gti: ExprRef,
    var_name: ExprRef,
}

/// Outcome of [`direct_next_parts`].
pub(super) enum DirectOutcome {
    Direct(DirectParts),
    Mismatch,
    Visitor,
}

/// Temp declaration/assignment value of a statement.
fn temp_value_of(stmt: &Stmt) -> Option<(i32, ExprRef)> {
    match stmt {
        Stmt::TempDecl { index, value, .. } => Some((*index, value.clone())),
        Stmt::TempAssign { index, value } => value.clone().map(|v| (*index, v)),
        _ => None,
    }
}

/// Direct-next detection of a loop body; drops the
/// direct next assignment(s) from `body` on match.
pub(super) fn direct_next_parts(
    body: &mut Vec<Stmt>,
    hn_obj: &ExprRef,
    hn_index: &ExprRef,
) -> DirectOutcome {
    let first_value = stmt_assign_value(&body[0])
        .map(|v| strip_not_coerced(&v))
        .or_else(|| temp_value_of(&body[0]).map(|(_, v)| strip_not_coerced(&v)));
    let direct = first_value.as_ref().and_then(|value| {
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
    });
    let Some((is_value, next_obj, next_index)) = direct else {
        return DirectOutcome::Visitor;
    };
    if !(expr_value_equals(&next_obj, hn_obj) && expr_value_equals(&next_index, hn_index)) {
        return DirectOutcome::Mismatch;
    }
    let (gti, var_name) = if let Some((temp_index, temp_raw)) = temp_value_of(&body[0]) {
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
    DirectOutcome::Direct(DirectParts {
        is_value,
        gti,
        var_name,
    })
}

/// Read-only inputs of [`rewrite_direct_for_in`].
pub(super) struct DirectRewriteInputs<'a> {
    pub hn_obj: &'a ExprRef,
    pub hn_index: &'a ExprRef,
    pub label: Option<i64>,
    pub loop_id: i64,
    pub hn_addr: i32,
    pub body: Vec<Stmt>,
}

/// Mutable outputs of [`rewrite_direct_for_in`].
pub(super) struct DirectRewriteOutputs<'a, 'c> {
    pub list: &'a mut Vec<Stmt>,
    pub loop_index: &'a mut usize,
    pub ctx: &'a mut Avm2FinalCtx<'c>,
}

/// Rewrites a direct enumeration loop as for-in.
pub(super) fn rewrite_direct_for_in(
    parts: DirectParts,
    inputs: &DirectRewriteInputs<'_>,
    outputs: &mut DirectRewriteOutputs<'_, '_>,
) {
    let hn_obj = inputs.hn_obj;
    let hn_index = inputs.hn_index;
    let label = inputs.label;
    let loop_id = inputs.loop_id;
    let hn_addr = inputs.hn_addr;
    let body = inputs.body.clone();
    let list = &mut *outputs.list;
    let loop_index = &mut *outputs.loop_index;
    let ctx = &mut *outputs.ctx;
    let DirectParts {
        is_value,
        gti,
        var_name,
    } = parts;
    let mut collection: Option<ExprRef> = Some(hn_obj.clone());
    if let ExprKind::Local { reg, .. } = &hn_obj.kind {
        scan_dead_setlocals(ScanDeadSetlocalsInputs {
            list,
            loop_index: &mut *loop_index,
            reg_index: *reg,
            is_obj_side: true,
            gti: &gti,
            hn_addr,
            collection: &mut collection,
            ctx,
        });
    }
    if let ExprKind::Local { reg, .. } = &hn_index.kind {
        scan_dead_setlocals(ScanDeadSetlocalsInputs {
            list,
            loop_index: &mut *loop_index,
            reg_index: *reg,
            is_obj_side: false,
            gti: &gti,
            hn_addr,
            collection: &mut collection,
            ctx,
        });
    }
    let in_expr = Expr::new(ExprKind::Binary {
        op: crate::graph::ir::BinOp::In,
        left: var_name,
        right: collection.unwrap_or_else(|| Expr::new(ExprKind::Empty)),
        coerce_left: None,
        coerce_right: None,
    });
    list[*loop_index] = Stmt::ForIn {
        each: is_value,
        expr: in_expr,
        body,
        label,
        loop_id,
    };
}
