// SPDX-License-Identifier: LGPL-3.0-or-later
//! Branch-command / if-expression / ternar hooks of
//! `AVM2Graph` (layout split of `final_hooks`):
//! `makeAllCommands`, `makeAllBranchCommands`,
//! `getIfExpression`, `handleTernar`.

use crate::flash::abc::avm2::model::new_function_avm2_item::NewFunctionAvm2Item;
use crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
use crate::flash::base_local_data::BaseLocalData;
use crate::graph::graph::GraphContext;
use crate::graph::translate_stack::TranslateStack;
use crate::ir::{BinOp, Dialect, Expr, ExprKind, ExprRef, Lit, Stmt};

use super::Avm2Graph;
use crate::graph::graph::base_make_all_commands;
use crate::graph::graph::base_make_all_commands_stmt;
use crate::graph::graph::print_state::PrintCx;
use crate::graph::graph::print_stmt_connected::make_all_commands_cmd;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::with_item_mut;
use crate::ir::print_arena::StmtList;

/// Strip coerce wrappers (Java `getNotCoerced`).
fn strip_coerce(expr: &ExprRef) -> ExprRef {
    match &expr.kind {
        ExprKind::Coerce { value, .. } => strip_coerce(value),
        _ => expr.clone(),
    }
}

impl Avm2Graph {
    /// Java `makeAllCommands`: drop anonymous-function
    /// stack items (often obfuscated), then base move.
    pub(super) fn make_all_commands_impl(
        &self,
        graph: &GraphContext,
        commands: &mut Vec<ItemId>,
        stack: &mut TranslateStack,
    ) {
        let _ = self;
        strip_new_functions(stack);
        base_make_all_commands(graph, commands, stack);
    }

    /// Java `makeAllCommands` on IR statements (step-7
    /// flip).
    pub(super) fn make_all_commands_stmt_impl(
        &self,
        graph: &GraphContext,
        cx: &mut PrintCx<'_>,
        commands: &mut Vec<Stmt>,
        stack: &mut TranslateStack,
    ) {
        let _ = self;
        strip_new_functions(stack);
        base_make_all_commands_stmt(graph, cx, commands, stack);
    }

    /// Java `makeAllBranchCommands`: ternar candidates
    /// keep new-functions via the base move; other
    /// branches use the AVM2 `makeAllCommands` strip.
    pub(super) fn make_all_branch_commands_impl(
        &self,
        graph: &GraphContext,
        cx: &mut PrintCx<'_>,
        list: &StmtList,
        stack: &mut TranslateStack,
        branches_leave_values: bool,
    ) {
        let _ = self;
        if branches_leave_values {
            make_all_commands_cmd(graph, cx, list, stack);
            return;
        }
        strip_new_functions(stack);
        make_all_commands_cmd(graph, cx, list, stack);
    }

    /// Java `getIfExpression`: pop the result; a
    /// dup-caused marked setlocal is cloned to the
    /// output with its value hidden.
    pub(super) fn get_if_expression_impl(
        &self,
        local_data: &dyn BaseLocalData,
        stack: &mut TranslateStack,
        output: &mut Vec<Stmt>,
    ) -> Option<ExprRef> {
        let _ = self;
        let ld = local_data.ir_local_data();
        let result = stack.pop_ir(&ld.shared, &ld.state, Dialect::As3);
        let caused_by_dup = stack
            .mark_rc("firstSetLocal")
            .as_ref()
            .and_then(|mark| mark.as_item::<SetLocalAvm2Item>())
            .is_some_and(|set_local| set_local.directly_caused_by_dup);
        if caused_by_dup {
            // Snapshot the mark before hiding its value:
            // the queued conversion must see pre-hide state.
            let cloned_id = stack.mark_id("firstSetLocal").map(|id| stack.copy_id(id));
            stack.with_mark_mut("firstSetLocal", |mark_id| {
                if let Some(id) = mark_id {
                    with_item_mut(id, |m| {
                        if let Some(set_local) = m.downcast_mut::<SetLocalAvm2Item>() {
                            set_local.hide_value = true;
                        }
                    });
                }
            });
            if let Some(cloned_id) = cloned_id {
                let stmts =
                    stack.convert_queue_ir(&[cloned_id], &ld.shared, &ld.state, Dialect::As3);
                output.extend(stmts);
            }
        }
        result
    }

    /// Java `handleTernar`: eq-null getproperty folds
    /// to a null-conditioned property access; neq-null
    /// folds to null-coalesce. The swf version reads
    /// `self.swf_version` (Java reads it from the
    /// local data built with the same value —
    /// documented equivalent).
    pub(super) fn handle_ternar_impl(
        &self,
        condition: &ExprRef,
        on_true: &ExprRef,
        on_false: &ExprRef,
    ) -> ExprRef {
        let conditional = || {
            Expr::at(
                ExprKind::Conditional {
                    cond: condition.clone(),
                    then_: on_true.clone(),
                    else_: on_false.clone(),
                },
                condition.line,
            )
        };
        if self.swf_version < 50 {
            return conditional();
        }
        if let ExprKind::Binary {
            op: BinOp::Eq,
            left,
            right,
            ..
        } = &condition.kind
            && matches!(right.kind, ExprKind::Lit(Lit::Null))
        {
            let on_false_nc = strip_coerce(on_false);
            if let ExprKind::Member {
                base: Some(obj), ..
            } = &on_false_nc.kind
                && obj == left
            {
                let new_kind = match on_false_nc.kind.clone() {
                    ExprKind::Member {
                        base,
                        display,
                        dot,
                        eval_name,
                        ty,
                        call_type,
                        name,
                        namespace,
                        ..
                    } => ExprKind::Member {
                        base,
                        display,
                        dot,
                        null_cond: true,
                        eval_name,
                        ty,
                        call_type,
                        name,
                        namespace,
                    },
                    other => other,
                };
                return Expr::at(new_kind, on_false_nc.line);
            }
        }
        if let ExprKind::Binary {
            op: BinOp::Neq,
            left,
            right,
            ..
        } = &condition.kind
            && matches!(right.kind, ExprKind::Lit(Lit::Null))
            && *on_true == *left
        {
            return Expr::at(
                ExprKind::Binary {
                    op: BinOp::NullCoalesce,
                    left: on_true.clone(),
                    right: on_false.clone(),
                    coerce_left: None,
                    coerce_right: None,
                },
                condition.line,
            );
        }
        conditional()
    }
}

/// Removes anonymous-function items from the stack
/// (Java `makeAllCommands` strip).
fn strip_new_functions(stack: &mut TranslateStack) {
    let mut i = 0;
    while i < stack.size() {
        if stack
            .item_at_rc(i)
            .as_ref()
            .and_then(|item| item.as_item::<NewFunctionAvm2Item>())
            .is_some()
        {
            stack.remove_item(i);
            continue;
        }
        i += 1;
    }
}
