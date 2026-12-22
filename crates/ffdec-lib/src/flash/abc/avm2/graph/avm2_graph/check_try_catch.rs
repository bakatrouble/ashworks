// SPDX-License-Identifier: LGPL-3.0-or-later
//! `checkTry` part B split: per-exception catch
//! printing and `TryAVM2Item` assembly (Java lines
//! 1537-1755).

use std::cell::RefCell;
use std::rc::Rc;

use crate::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
use crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
use crate::flash::abc::avm2::model::with_object_avm2_item::WithObjectAvm2Item;
use crate::flash::abc::avm2_local_data::Avm2LocalData;
use crate::flash::base_local_data::BaseLocalData;
use crate::graph::graph::GraphContext;
use crate::graph::graph::print_state::PrintCx;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::item_arena::with_item;
use crate::graph::stop_part_kind::StopPartKind;
use crate::graph::translate_stack::TranslateStack;
use crate::ir::print_arena::StmtList;

use super::Avm2Graph;
use super::FINALLY_KIND_STACK_BASED;
use super::check_try::TryDetection;
use super::check_try_catch_helpers::{CatchFinishArgs, CatchOneArgs};

/// Arguments for [`check_try_catch`].
pub(super) struct CheckTryCatchArgs<'a1, 'a2, 'a3, 'a4, 'a5, 'a6, 'a7> {
    pub graph: &'a1 mut GraphContext,
    pub cx: &'a3 mut PrintCx<'a2>,
    pub current_ret: &'a4 StmtList,
    pub stack: &'a5 mut TranslateStack,
    pub stop_part: &'a6 [GraphPartRef],
    pub stop_part_kind: &'a7 [StopPartKind],
    pub recursion_level: i32,
    pub detection: TryDetection,
}

impl Avm2Graph {
    /// Prints catch blocks and assembles the try
    /// item (Java `checkTry` second half). Returns
    /// `true` when a try was handled (Java `true`).
    #[must_use]
    pub(super) fn check_try_catch(
        &self,
        args: CheckTryCatchArgs<'_, '_, '_, '_, '_, '_, '_>,
    ) -> bool {
        let CheckTryCatchArgs {
            graph,
            cx,
            current_ret,
            stack,
            stop_part,
            stop_part_kind,
            recursion_level,
            detection,
        } = args;
        let TryDetection {
            catched_exceptions,
            catched_ids,
            finally_exception,
            finally_index,
            switched_reg,
            try_commands,
            finally_commands,
            finally_target_items,
            inlined_finally,
            finally_as_unnamed,
            default_part,
            finally_part,
            ex_after_part,
            after_part,
            catch_after_parts,
        } = detection;

        let mut catch_commands: Vec<Vec<crate::ir::Stmt>> = Vec::new();
        for ex in &catched_exceptions {
            catch_commands.push(self.check_try_catch_one(
                CatchOneArgs {
                    graph: &mut *graph,
                    cx: &mut *cx,
                    stack: &mut *stack,
                    stop_part,
                    stop_part_kind,
                    ex_after_part: &ex_after_part,
                    default_part: &default_part,
                    finally_part: &finally_part,
                    catch_after_parts: &catch_after_parts,
                    finally_index,
                    switched_reg,
                },
                ex,
            ));
        }

        Self::check_try_catch_finish(CatchFinishArgs {
            graph: &mut *graph,
            cx: &mut *cx,
            current_ret,
            stack: &mut *stack,
            stop_part,
            stop_part_kind,
            recursion_level,
            catched_ids,
            finally_index,
            inlined_finally,
            finally_as_unnamed,
            catch_commands,
            finally_commands,
            try_commands,
            finally_target_items,
            finally_exception,
            after_part,
            catched_exceptions,
            switched_reg,
        })
    }
}

fn is_exception_value(value: &crate::ir::ExprRef) -> bool {
    match &value.kind {
        crate::ir::ExprKind::Coerce { value: inner, .. } => is_exception_value(inner),
        crate::ir::ExprKind::Exception { .. } => true,
        _ => false,
    }
}

/// Selector discard of [`Avm2Graph::check_try_catch_one`].
pub(super) fn catch_discard_selector(
    local_data: &Rc<RefCell<dyn BaseLocalData>>,
    st2: &mut TranslateStack,
    finally_index: i32,
    has_finally_part: bool,
    catch_cx: &PrintCx<'_>,
    current_catch_commands: &mut Vec<crate::ir::Stmt>,
) {
    // An unconditional exit in finally makes its
    // dispatch switch unreachable. Discard the
    // selector left by the catch before entering
    // that finally.
    let finally_kind = {
        let borrowed = local_data.borrow();
        borrowed
            .as_any()
            .downcast_ref::<Avm2LocalData>()
            .and_then(|data| data.finally_kinds.get(&finally_index).copied())
    };
    let skip_selector_pop = {
        let borrowed = local_data.borrow();
        borrowed
            .as_any()
            .downcast_ref::<Avm2LocalData>()
            .is_some_and(|data| data.ignored_switches.contains_key(&finally_index))
    };
    if has_finally_part
        && finally_kind == Some(FINALLY_KIND_STACK_BASED)
        && !skip_selector_pop
        && !st2.is_empty()
        && st2.peek_rc().is_some_and(|peek| {
            peek.as_any()
                .downcast_ref::<IntegerValueAvm2Item>()
                .is_some()
        })
    {
        st2.pop();
    }
    {
        let ld = catch_cx.ir_ld();
        let dialect = catch_cx.dialect();
        st2.finish_block_stmts(current_catch_commands, true, &ld, dialect);
    }
}

/// Temp/with cleanup of [`Avm2Graph::check_try_catch_one`].
pub(super) fn catch_cleanup_commands(
    cx: &PrintCx<'_>,
    current_catch_commands: &mut Vec<crate::ir::Stmt>,
    switched_reg: i32,
) {
    let mut temp_exception_pos = 0usize;
    if current_catch_commands
        .first()
        .is_some_and(|item| matches!(item, crate::ir::Stmt::With { .. }))
    {
        temp_exception_pos += 1;
    }
    while current_catch_commands.len() > temp_exception_pos
        && matches!(
            &current_catch_commands[temp_exception_pos],
            crate::ir::Stmt::TempAssign {
                value: Some(value), ..
            } if is_exception_value(value)
        )
    {
        current_catch_commands.remove(temp_exception_pos);
    }
    'loop_with: while current_catch_commands
        .first()
        .is_some_and(|item| matches!(item, crate::ir::Stmt::With { .. }))
    {
        let with_scope_reg = match &current_catch_commands[0] {
            crate::ir::Stmt::With { target, .. } => match &target.kind {
                crate::ir::ExprKind::Local { reg, .. } => Some(*reg),
                _ => None,
            },
            _ => None,
        };
        if let Some(reg_id) = with_scope_reg {
            // Read-only scope-stack scan: inspect the
            // borrowed items in place instead of
            // deep-cloning the whole scope stack per
            // catch-with check (gdb-sampled clone storm
            // on nested-with bodies).
            let has_with_scope = {
                let borrowed = cx.local_data.borrow();
                borrowed
                    .as_any()
                    .downcast_ref::<Avm2LocalData>()
                    .is_some_and(|data| {
                        data.local_scope_stack.borrow().items().iter().any(|item| {
                            item.as_any()
                                .downcast_ref::<WithObjectAvm2Item>()
                                .and_then(|with_object| {
                                    with_item(with_object.scope, |item| {
                                        item.as_any()
                                            .downcast_ref::<SetLocalAvm2Item>()
                                            .map(|sl| sl.reg_index)
                                    })
                                    .unwrap_or_default()
                                })
                                .is_some_and(|reg_index| reg_index == reg_id)
                        })
                    })
            };
            if has_with_scope {
                current_catch_commands.remove(0);
                // The set_local_pos_to_get_local_pos
                // bookkeeping below the legacy with-item
                // read instruction addresses the IR
                // statement does not carry; the map is
                // only read by the (seamed) checkSwitch
                // optimization, so the update is skipped.
                continue 'loop_with;
            }
        }
        break;
    }
    if current_catch_commands.last().is_some_and(
        |item| matches!(item, crate::ir::Stmt::AssignLocal { reg, .. } if *reg == switched_reg),
    ) {
        current_catch_commands.pop();
    }
}
