// SPDX-License-Identifier: LGPL-3.0-or-later
//! AVM2 `finalProcess` on the IR (D3): port of
//! Java `AVM2Graph.finalProcess` orchestration
//! (enumeration re-check, switch merge, level-0 trims,
//! HasNext-if conversion) ending with the base segment;
//! cleanup/bottom/exception segments live in
//! `cleanup`. Runs at the AVM2
//! conversion boundary from captured data
//! the final-process data out of translate.

pub(crate) mod bottom;
pub mod cleanup;
pub mod comma;
pub(crate) mod enumeration;
pub(crate) mod enumeration_direct;
pub(crate) mod equal;
pub(crate) mod equal_groups;
pub(crate) mod filter;
pub(crate) mod find;
pub mod invert;
pub(crate) mod switch;
pub(crate) mod switch_fold;

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use ash_abc_core::structured::Abc;

use crate::flash::abc::avm2::avm2_code::Avm2Code;
use crate::flash::final_process_local_data::FinalProcessLocalData;

use crate::graph::fast_hasher::FastHashSet;
use crate::ir::final_process::base_final_process;
use crate::ir::final_process::cond_tails::check::is_block_stmt;
use crate::ir::{Expr, ExprKind, ExprRef, Stmt};

/// Context threaded through the AVM2 final-process
/// segments (captured data + boundary services).
pub struct Avm2FinalCtx<'a> {
    /// Captured final-process data (mutable: bottom
    /// segment and cleanup write through it, as Java).
    pub data: &'a mut FinalProcessLocalData,
    /// AVM2 code for address->position translation.
    pub code: Rc<RefCell<Avm2Code>>,
    /// Owning ABC (constant pool for slot names).
    pub abc: Rc<Abc>,
    /// Source addresses by converted-expr pointer.
    pub expr_addrs: &'a HashMap<usize, i32>,
}

impl Avm2FinalCtx<'_> {
    /// Java `adr2pos` (unknown addresses map to -1).
    #[must_use]
    pub fn adr2pos(&self, addr: i32) -> i32 {
        if addr < 0 {
            return -1;
        }
        self.code.borrow().adr2pos(i64::from(addr)).unwrap_or(-1)
    }

    /// Recorded source address for an expression.
    #[must_use]
    pub fn expr_addr(&self, expr: &ExprRef) -> i32 {
        self.expr_addrs
            .get(&(Rc::as_ptr(expr).cast::<()>() as usize))
            .copied()
            .unwrap_or(-1)
    }

    /// Recorded source address by position in a list item
    /// expression (0 when untracked).
    #[must_use]
    pub fn usages_of(&self, ip: i32) -> FastHashSet<i32> {
        self.data.get_register_usage(ip)
    }
}

/// Strips coerce/convert wrappers (Java `getNotCoerced`).
#[must_use]
pub fn strip_not_coerced(expr: &ExprRef) -> ExprRef {
    let mut cur = expr.clone();
    loop {
        match &cur.kind {
            ExprKind::Coerce { value, .. } | ExprKind::Convert { value, .. } => {
                cur = value.clone();
            }
            _ => return cur,
        }
    }
}

/// Assigned value of a set-local/set-property/set-slot
/// statement or expression form (Java `setTypeValue`).
#[must_use]
pub fn stmt_assign_value(stmt: &Stmt) -> Option<ExprRef> {
    match stmt {
        Stmt::AssignLocal { value, .. } | Stmt::Assign { value, .. } => value.clone(),
        Stmt::Expr(e) => match &e.kind {
            ExprKind::AssignLocal { value, .. } | ExprKind::Assign { value, .. } => value.clone(),
            _ => None,
        },
        _ => None,
    }
}

/// Java `AnyItem` stand-in (`§§any()`), as the
/// converter's opaque capture renders it
/// (`AnyItem.java:31`).
#[must_use]
pub fn any_expr() -> ExprRef {
    Expr::new(ExprKind::Opaque {
        name: Rc::from("AnyItem"),
        rendered: Rc::from("§§any()"),
        prec: 17,
    })
}

/// Local-register read expression for a set-local
/// statement (Java `SetLocalAVM2Item.getObject`): the
/// register read typed by the assigned value's return
/// type (`value.returnType()`), or untyped when the
/// value carries none.
fn set_local_object(stmt: &Stmt, reg: i32) -> ExprRef {
    let ty = stmt_assign_value(stmt).and_then(|value| {
        let name = crate::ir::query::return_type_name(&value)?;
        Some(crate::ir::TypeExpr {
            name: Rc::from(name.as_str()),
            is_type_item: crate::ir::query::return_type_is_type_item(&value),
            key: crate::ir::query::return_type_key(&value),
        })
    });
    Expr::new(ExprKind::Local {
        reg,
        computed: None,
        ty,
        declared_ty: None,
    })
}

/// Object of a set-type statement, full form (legacy
/// `set_type_object_full`, Java `SetTypeAVM2Item`
/// `getObject` over all five set items): local reg for
/// set-local, the target read form (get-property /
/// get-slot / get-super) for the others, `AnyItem`
/// when the statement carries no assignment.
#[must_use]
pub fn stmt_assign_object_full(stmt: &Stmt) -> ExprRef {
    match stmt {
        Stmt::AssignLocal { reg, .. } => set_local_object(stmt, *reg),
        Stmt::Expr(e) => match &e.kind {
            ExprKind::AssignLocal { reg, .. } => set_local_object(stmt, *reg),
            ExprKind::Assign { target, .. } => target.clone(),
            _ => any_expr(),
        },
        Stmt::Assign { target, .. } => target.clone(),
        Stmt::TempDecl { index, .. } | Stmt::TempAssign { index, .. } => {
            Expr::new(ExprKind::Temp {
                index: *index,
                value: None,
                dup_src: false,
                dup: false,
                set: false,
                declaration: false,
            })
        }
        _ => any_expr(),
    }
}

/// Object of a set-type statement, enumeration form
/// (legacy `check_enumeration_helpers::set_type_object`):
/// local reg for set-local and the get-property target
/// for set-property only; every other set item (slot,
/// super, init-property) yields `AnyItem`.
#[must_use]
pub fn stmt_assign_object_enum(stmt: &Stmt) -> ExprRef {
    let from_expr = |e: &ExprRef| match &e.kind {
        ExprKind::AssignLocal { reg, .. } => set_local_object(stmt, *reg),
        ExprKind::Assign {
            target,
            init_property: false,
            ..
        } if matches!(
            target.kind,
            ExprKind::Member { .. } | ExprKind::Local { .. }
        ) =>
        {
            target.clone()
        }
        _ => any_expr(),
    };
    match stmt {
        Stmt::AssignLocal { reg, .. } => set_local_object(stmt, *reg),
        Stmt::Expr(e) => from_expr(e),
        Stmt::Assign { target, .. }
            if matches!(
                target.kind,
                ExprKind::Member { .. } | ExprKind::Local { .. }
            ) =>
        {
            target.clone()
        }
        Stmt::TempDecl { index, .. } | Stmt::TempAssign { index, .. } => {
            Expr::new(ExprKind::Temp {
                index: *index,
                value: None,
                dup_src: false,
                dup: false,
                set: false,
                declaration: false,
            })
        }
        _ => any_expr(),
    }
}

/// AVM2 `finalProcessAll` walk (Java `finalProcessAll`
/// with the AVM2 `finalProcess` override): per list,
/// AVM2 segments then base, recurse subs, then AVM2
/// after (base-after + exception-set removal).
pub fn final_process_all_avm2(stmts: &mut Vec<Stmt>, ctx: &mut Avm2FinalCtx<'_>) {
    walk(stmts, 0, ctx);
}

fn walk(list: &mut Vec<Stmt>, level: i32, ctx: &mut Avm2FinalCtx<'_>) {
    crate::ir::final_process::avm2::enumeration::enumeration_recheck(list, ctx);
    crate::ir::final_process::avm2::switch::merge_switches(list);
    // Seam-2 fold keys on whole-body read counts, so it
    // only runs on the top-level list (nested switches
    // decline; see `fold_switch_scrutinee_temps`).
    if level == 0 {
        crate::ir::final_process::avm2::switch_fold::fold_switch_scrutinee_temps(list, ctx);
    }
    if level == 0 && matches!(list.last(), Some(Stmt::Return(None))) {
        list.pop();
    }
    if level == 0 {
        crate::ir::final_process::avm2::cleanup::final_process_self_assignments(list, ctx);
    }
    has_next_ifs(list);
    crate::ir::final_process::avm2::cleanup::final_process_cleanup(list, ctx);
    crate::ir::final_process::avm2::bottom::final_process_bottom_setlocals(list, ctx);
    base_final_process(list);
    crate::ir::final_process::avm2::comma::lift_comma_headers(list);
    crate::ir::final_process::avm2::invert::simplify_negated_comparisons(list);
    let mut block_indices: Vec<usize> = Vec::new();
    for (i, item) in list.iter().enumerate() {
        if is_block_stmt(item) {
            block_indices.push(i);
        }
    }
    for idx in block_indices {
        match &mut list[idx] {
            Stmt::While { cond, body, .. }
            | Stmt::UniversalLoop { cond, body, .. }
            | Stmt::DoWhile { cond, body, .. } => {
                walk_exprs(cond, level + 1, ctx);
                walk(body, level + 1, ctx);
            }
            Stmt::For {
                init, body, step, ..
            } => {
                walk_exprs(init, level + 1, ctx);
                walk(body, level + 1, ctx);
                walk_exprs(step, level + 1, ctx);
            }
            _ => {
                for sub in list[idx].subs_mut() {
                    walk(sub, level + 1, ctx);
                }
            }
        }
    }
    crate::ir::final_process::after::base_final_process_after(list, level);
    crate::ir::final_process::avm2::cleanup::final_process_exception_sets(list, ctx);
}

/// Legacy `getSubs` expression lists (while/do-while
/// conditions, for init/step): `finalProcessAll`
/// recurses into them as lists (Java `getSubs` order:
/// expression/first, body, final/step). Only the
/// segments that can fire on expression items run here:
/// cleanup finally-exception removal, bottom hoisting,
/// and exception-set removal (after-hook position).
fn walk_exprs(exprs: &mut Vec<ExprRef>, _level: i32, ctx: &mut Avm2FinalCtx<'_>) {
    crate::ir::final_process::avm2::cleanup::cleanup_exprs_finally(exprs, ctx);
    crate::ir::final_process::avm2::bottom::bottom_setlocals_exprs(exprs, ctx);
    crate::ir::final_process::avm2::cleanup::exception_sets_exprs(exprs, ctx);
}

/// Java `finalProcess` HasNext-if segment: converts
/// `if (hasNext)` bodies starting with a
/// nextvalue/nextname assignment into for-in /
/// for-each-in items.
fn has_next_ifs(list: &mut Vec<Stmt>) {
    let mut i = 0;
    while i < list.len() {
        let Stmt::If {
            cond, then_, els, ..
        } = &list[i]
        else {
            i += 1;
            continue;
        };
        let (hn_obj, negated) = if let ExprKind::HasNext { obj, .. } = &cond.kind {
            (obj.clone(), false)
        } else if let ExprKind::Unary {
            op: crate::ir::UnOp::Not,
            operand,
            ..
        } = &cond.kind
            && matches!(operand.kind, ExprKind::HasNext { .. })
        {
            let ExprKind::HasNext { obj, .. } = &operand.kind else {
                unreachable!("checked above");
            };
            (obj.clone(), true)
        } else {
            i += 1;
            continue;
        };
        let candidate: Option<Stmt> = if negated {
            els.first().cloned().or_else(|| list.get(i + 1).cloned())
        } else {
            then_.first().cloned()
        };
        let Some(candidate) = candidate else {
            i += 1;
            continue;
        };
        let Some(candidate_value) = stmt_assign_value(&candidate).map(|v| strip_not_coerced(&v))
        else {
            i += 1;
            continue;
        };
        let is_value = matches!(candidate_value.kind, ExprKind::Next { value: true, .. });
        let is_name = matches!(candidate_value.kind, ExprKind::Next { value: false, .. });
        if !is_value && !is_name {
            i += 1;
            continue;
        }
        // Replacement applies: perform the Java mutations.
        let (mut body, nextbody): (Vec<Stmt>, Vec<Stmt>) = if negated {
            let (mut body, nextbody) = {
                let Stmt::If { then_, els, .. } = &mut list[i] else {
                    unreachable!("checked above");
                };
                (std::mem::take(els), std::mem::take(then_))
            };
            while list.len() > i + 1 {
                body.push(list.remove(i + 1));
            }
            (body, nextbody)
        } else {
            let Stmt::If { then_, els, .. } = &mut list[i] else {
                unreachable!("checked above");
            };
            (std::mem::take(then_), std::mem::take(els))
        };
        let sti = body.remove(0);
        let in_expr = Expr::new(ExprKind::Binary {
            op: crate::ir::BinOp::In,
            left: stmt_assign_object_full(&sti),
            right: hn_obj.unwrap_or_else(|| Expr::new(ExprKind::Empty)),
            coerce_left: None,
            coerce_right: None,
        });
        let repl = Stmt::ForIn {
            each: is_value,
            expr: in_expr,
            body,
            label: None,
            loop_id: 0,
        };
        list[i] = repl;
        for (offset, item) in nextbody.into_iter().enumerate() {
            list.insert(i + 1 + offset, item);
        }
        i += 1;
    }
}
