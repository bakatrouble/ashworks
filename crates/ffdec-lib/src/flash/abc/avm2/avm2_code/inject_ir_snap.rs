// SPDX-License-Identifier: LGPL-3.0-or-later
//! Snapshot collection + per-item processing for the IR
//! `injectDeclarations` walk (`inject_ir.rs`): mirrors
//! the legacy snapshot loop (current item first, then
//! `visitRecursivelyNoBlock` descendants) over IR
//! statements/expressions.

use crate::flash::abc::avm2::avm2_code::inject_handlers_ir_args::HandleSetPropertyDeclarationIrArgs;
use crate::flash::abc::avm2::avm2_code::inject_handlers_ir_args::HandleSetSlotDeclarationIrArgs;
use std::collections::HashSet;
use std::rc::Rc;

use ash_abc_core::structured::Trait;

use crate::ir::query;
use crate::ir::{ExprKind, ExprRef, Stmt, UnOp};

use super::inject_declare_ir::{DeclAssign, handle_declare_reg_ir};
use super::inject_handlers_ir::{
    ListCtx, handle_set_property_declaration_ir, handle_set_slot_declaration_ir,
};
use super::inject_ir::InjectState;
use super::inject_ir_decl::{hide_value, insert_wrapped_before};

/// Snapshot entry (statement or expression clone).
#[derive(Debug, Clone)]
pub(super) enum Snap {
    /// Statement snapshot.
    Stmt(Stmt),
    /// Expression snapshot.
    Expr(ExprRef),
}

/// Whether a statement is a block item (Java
/// `instanceof Block`) for the subs-recursion check.
pub(super) fn is_block_ir(stmt: &Stmt) -> bool {
    matches!(
        stmt,
        Stmt::If { .. }
            | Stmt::While { .. }
            | Stmt::UniversalLoop { .. }
            | Stmt::DoWhile { .. }
            | Stmt::For { .. }
            | Stmt::ForIn { .. }
            | Stmt::Switch { .. }
            | Stmt::Try { .. }
            | Stmt::Goto { .. }
    )
}

fn is_candidate_expr_kind(kind: &ExprKind) -> bool {
    matches!(
        kind,
        ExprKind::AssignLocal { .. }
            | ExprKind::Assign { .. }
            | ExprKind::Unary {
                op: UnOp::PostInc | UnOp::PostDec | UnOp::PreInc,
                ..
            }
    )
}

/// Collects snapshot descendants of a statement (Java
/// `visitRecursivelyNoBlock` children): its no-block
/// expressions, plus sublist statements when the kind
/// descends (universal loops, AS2 clauses). The top
/// statement itself is already snapshot position 0, so
/// an `Expr` statement's own expression is not
/// re-collected when `include_self` is false.
pub(super) fn collect_from_stmt(
    stmt: &Stmt,
    include_self: bool,
    out: &mut Vec<Snap>,
    visited: &mut HashSet<usize>,
) {
    if include_self && matches!(stmt, Stmt::AssignLocal { .. } | Stmt::Assign { .. }) {
        out.push(Snap::Stmt(stmt.clone()));
    }
    if let Stmt::Expr(e) = stmt
        && !include_self
    {
        collect_children_of_expr(e, out, visited);
    } else {
        for e in stmt.no_block_exprs() {
            collect_from_expr(&e, out, visited);
        }
    }
    if stmt.descends_no_block(crate::ir::Dialect::As3) {
        for sub in stmt.subs() {
            for s in sub {
                collect_from_stmt(s, true, out, visited);
            }
        }
    }
}

fn collect_from_expr(expr: &ExprRef, out: &mut Vec<Snap>, visited: &mut HashSet<usize>) {
    // Legacy `visitRecursivelyNoBlock` dedupes by item
    // identity before descending (shared dup DAGs walk
    // once per distinct node).
    let key = Rc::as_ptr(expr).cast::<()>() as usize;
    if !visited.insert(key) {
        return;
    }
    if is_candidate_expr_kind(&expr.kind) {
        out.push(Snap::Expr(expr.clone()));
    }
    collect_children_of_expr(expr, out, visited);
}

/// Collects snapshot descendants below an expression
/// (without the expression itself).
pub(super) fn collect_children_of_expr(
    expr: &ExprRef,
    out: &mut Vec<Snap>,
    visited: &mut HashSet<usize>,
) {
    match &expr.kind {
        // Legacy `visitChildren` on locals walks only the
        // base value slot (never computed), mirroring here.
        // Java `DuplicateItem.visit` and
        // `TemporaryItem.visit` are empty: dup-value
        // subtrees (historical assignment chains) are not
        // snapshot candidates. Only `DuplicateSourceItem`
        // (`dup_src`) and set-temporary values walk.
        ExprKind::Local { .. }
        | ExprKind::Temp {
            set: false,
            dup_src: false,
            ..
        } => {}
        ExprKind::As2Function { body, .. } => {
            for s in body {
                collect_from_stmt(s, true, out, visited);
            }
        }
        _ => {
            for child in query::children(expr) {
                collect_from_expr(&child, out, visited);
            }
        }
    }
}

/// Assignment parts of a statement/expression snapshot.
fn assign_parts(snap: &Snap) -> Option<(ExprRef, Option<ExprRef>, Option<Rc<str>>)> {
    match snap {
        Snap::Stmt(Stmt::Assign {
            target,
            value,
            compound,
            ..
        }) => Some((target.clone(), value.clone(), compound.clone())),
        Snap::Expr(e)
            if matches!(
                e.kind,
                ExprKind::Assign {
                    init_property: false,
                    ..
                }
            ) =>
        {
            let ExprKind::Assign {
                target,
                value,
                compound,
                ..
            } = &e.kind
            else {
                unreachable!()
            };
            Some((target.clone(), value.clone(), compound.clone()))
        }
        _ => None,
    }
}

/// Arguments for [`process_snap`].
pub(super) struct ProcessSnapArgs<'a1, 'a2, 'a3, 'a4, 'a5, 'a6, 'a7, 'a8> {
    pub snap: &'a1 Snap,
    pub is_current: bool,
    pub index: usize,
    pub ctx: &'a3 mut ListCtx<'a2>,
    pub inserted: &'a4 mut usize,
    pub state: &'a6 mut InjectState<'a5>,
    pub param_names: &'a7 [String],
    pub trait_entries: &'a8 [(String, Trait)],
    pub minreg: i32,
}

/// SetLocal forms of one snapshot (statement and
/// expression shapes).
fn snap_set_local_forms(snap: &Snap) -> Option<DeclAssign> {
    match snap {
        Snap::Stmt(Stmt::AssignLocal {
            reg,
            value,
            compound_op,
            compound_value,
            ty,
            hide_value,
            declared: _,
        }) => Some(DeclAssign::AssignLocalStmt {
            reg: *reg,
            value: value.clone(),
            compound_op: compound_op.clone(),
            compound_value: compound_value.clone(),
            ty: ty.clone(),
            hide_value: *hide_value,
        }),
        Snap::Expr(e) => {
            if let ExprKind::AssignLocal {
                reg,
                value,
                compound_op,
                compound_value,
                ty,
                hide_value,
                ..
            } = &e.kind
            {
                Some(DeclAssign::AssignLocalExpr {
                    reg: *reg,
                    value: value.clone(),
                    compound_op: compound_op.clone(),
                    compound_value: compound_value.clone(),
                    ty: ty.clone(),
                    hide_value: *hide_value,
                })
            } else {
                None
            }
        }
        Snap::Stmt(_) => None,
    }
}

/// Processes one snapshot entry (legacy snapshot loop
/// body). A top-level `Stmt::Expr` wrapping a candidate
/// expression is the current item (converter statement
/// forms for set-local/set-property ride `Stmt::Expr`).
pub(super) fn process_snap(args: ProcessSnapArgs<'_, '_, '_, '_, '_, '_, '_, '_>) {
    let ProcessSnapArgs {
        snap,
        is_current,
        index,
        ctx,
        inserted,
        state,
        param_names,
        trait_entries,
        minreg,
    } = args;
    let normalized_owned: Snap;
    let snap = match snap {
        Snap::Stmt(Stmt::Expr(e)) => {
            normalized_owned = Snap::Expr(e.clone());
            &normalized_owned
        }
        other => other,
    };
    // SetLocal path.
    let set_local: Option<DeclAssign> = snap_set_local_forms(snap);
    if let Some(assign) = &set_local {
        let reg = match assign {
            DeclAssign::AssignLocalStmt { reg, .. } | DeclAssign::AssignLocalExpr { reg, .. } => {
                *reg
            }
            _ => unreachable!(),
        };
        let (wrapped, declared_now) =
            handle_declare_reg_ir(minreg, assign, &mut state.declared_registers, reg);
        if declared_now && let Some(wrapped) = wrapped {
            if is_current {
                ctx.replace_at(index, wrapped);
            } else {
                insert_wrapped_before(ctx, index, hide_value(wrapped));
                *inserted += 1;
            }
        }
        return;
    }

    // PostInc/PreInc object bookkeeping.
    if let Snap::Expr(e) = snap
        && let ExprKind::Unary {
            op: UnOp::PostInc | UnOp::PostDec | UnOp::PreInc,
            operand,
            ..
        } = &e.kind
        && let ExprKind::Local { reg, .. } = &operand.kind
    {
        let _ = handle_declare_reg_ir(
            minreg,
            &DeclAssign::PostInc { expr: e.clone() },
            &mut state.declared_registers,
            *reg,
        );
        return;
    }

    // SetProperty/SetSlot paths.
    if let Some((target, value, compound_op)) = assign_parts(snap) {
        match &target.kind {
            ExprKind::Member { .. } => {
                handle_set_property_declaration_ir(HandleSetPropertyDeclarationIrArgs {
                    target: &target,
                    value: value.as_ref(),
                    compound_op: compound_op.as_deref(),
                    is_current,
                    index,
                    items: ctx,
                    inserted,
                    param_names,
                    trait_entries,
                    constants: state.constants,
                    used_deobfuscations: state.used_deobfuscations,
                    declared_slots: &mut state.declared_slots,
                    declared_properties: &mut state.declared_properties,
                });
            }
            ExprKind::Slot { .. } => {
                handle_set_slot_declaration_ir(HandleSetSlotDeclarationIrArgs {
                    target: &target,
                    value: value.as_ref(),
                    compound_op: compound_op.as_deref(),
                    is_current,
                    index,
                    items: ctx,
                    inserted,
                    param_names,
                    trait_entries,
                    constants: state.constants,
                    used_deobfuscations: state.used_deobfuscations,
                    declared_slots: &mut state.declared_slots,
                    declared_properties: &mut state.declared_properties,
                });
            }
            _ => {}
        }
    }
}
