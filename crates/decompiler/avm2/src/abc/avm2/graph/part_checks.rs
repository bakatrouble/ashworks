// SPDX-License-Identifier: LGPL-3.0-or-later
//! Part-check hooks split of `AVM2Graph`:
//! `checkPartWithOutput`, `checkPart`,
//! `isPartEmpty`, `checkGraph`.

use crate::abc::avm2::instructions::avm2_instructions;
use crate::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
use crate::abc::avm2_local_data::Avm2LocalData;
use ffdec_graph::base_local_data::BaseLocalData;
use ffdec_graph::graph_part::{GraphPartRef, part_eq};
use ffdec_graph::model::any_item::AnyItem;
use ffdec_graph::translate_stack::TranslateStack;

use super::Avm2Graph;
use super::finally_switch_search::is_opcode;
use ffdec_graph::GraphContext;
use ffdec_graph::ir::print_arena::StmtList;
use ffdec_graph::item_arena::alloc_current;
use ffdec_graph::print::print_state::PrintCx;
use ffdec_graph::structure::make_graph::search_part;

impl Avm2Graph {
    /// Java `finallyThrowParts.containsValue(part)` scan;
    /// part range hoisted out of the per-value borrow pair.
    pub(super) fn finally_throw_contains(local_data: &Avm2LocalData, part: &GraphPartRef) -> bool {
        let part_range = {
            let borrowed = part.borrow();
            (borrowed.start, borrowed.end)
        };
        local_data.finally_throw_parts.values().any(|value| {
            std::rc::Rc::ptr_eq(value, part) || {
                let borrowed = value.borrow();
                (borrowed.start, borrowed.end) == part_range
            }
        })
    }

    /// Java `checkPart` body (null-output dispatch).
    pub(super) fn check_part_avm2(
        _graph: &GraphContext,
        local_data: &dyn BaseLocalData,
        prev: Option<&GraphPartRef>,
        part: &GraphPartRef,
    ) -> Option<GraphPartRef> {
        let data = local_data.as_any().downcast_ref::<Avm2LocalData>()?;
        // Fast path (Java passes a null stack here and every
        // stack/output use below is prev/output guarded): with
        // no prev, only the finally-throw scan can reject.
        if prev.is_none() {
            return if Self::finally_throw_contains(data, part) {
                None
            } else {
                Some(part.clone())
            };
        }
        // Reused scratch stack (allocation per checkPart
        // dominated reachability walks). The
        // null-output impl never pushes, and `clear` guards
        // reuse anyway.
        thread_local! {
            static SCRATCH_STACK: std::cell::RefCell<TranslateStack> =
                std::cell::RefCell::new(TranslateStack::new(None));
        }
        SCRATCH_STACK.with(|cell| {
            let mut stack = cell.borrow_mut();
            stack.clear();
            Self::check_part_with_output_avm2(None, &mut stack, data, prev, part)
        })
    }

    /// Java `checkPartWithOutput` (output may be
    /// `None` from `checkPart`).
    pub(super) fn check_part_with_output_avm2(
        output: Option<&StmtList>,
        stack: &mut TranslateStack,
        local_data: &Avm2LocalData,
        prev: Option<&GraphPartRef>,
        part: &GraphPartRef,
    ) -> Option<GraphPartRef> {
        if Self::finally_throw_contains(local_data, part) {
            return None;
        }
        if let Some(prev_part) = prev {
            if !local_data.in_get_loops
                && local_data
                    .ignored_switches
                    .values()
                    .any(|value| part_eq(value, prev_part))
            {
                return None;
            }
            if let Some(jump_target) = local_data.finally_jump_target(prev_part) {
                let mut switch_part: Option<GraphPartRef> = None;
                let mut switched_reg: i32 = -1;
                for gp in jump_target.borrow().refs.clone() {
                    if local_data
                        .ignored_switches
                        .values()
                        .any(|value| part_eq(value, &gp))
                    {
                        let finally_index = local_data
                            .ignored_switches
                            .iter()
                            .find(|(_, value)| part_eq(value, &gp))
                            .map_or(-1, |(index, _)| *index);
                        switch_part = Some(gp.clone());
                        switched_reg = local_data
                            .switched_regs
                            .get(&finally_index)
                            .copied()
                            .unwrap_or(-1);
                        break;
                    }
                }
                let _ = switch_part;
                if let Some(output_list) = output
                    && switched_reg > -1
                {
                    let mut borrowed = output_list.borrow_mut();
                    let should_remove = borrowed.items().last().is_some_and(|item| {
                        matches!(item, ffdec_graph::ir::Stmt::AssignLocal { reg, .. } if *reg == switched_reg)
                    });
                    if should_remove {
                        let len = borrowed.len();
                        borrowed.remove_at(len - 1);
                    }
                    drop(borrowed);
                }
                let finally_index = local_data
                    .finally_jumps_to_finally_index
                    .iter()
                    .find(|(source, _)| part_eq(source, prev_part))
                    .map_or(-1, |(_, index)| *index);
                if output.is_some()
                    && local_data
                        .finally_indices_with_double_push
                        .contains(&finally_index)
                {
                    let default_part = local_data
                        .finally_index_to_default_graph_part
                        .get(&finally_index)
                        .cloned()
                        .flatten();
                    match default_part {
                        None => {
                            stack.push(alloc_current(Box::new(AnyItem::new())));
                        }
                        Some(part_ref) => {
                            if !part_eq(&part_ref, &jump_target) {
                                stack.push(alloc_current(Box::new(AnyItem::new())));
                            }
                        }
                    }
                }
                if let Some(output_list) = output {
                    if switched_reg == -1
                        && !stack.is_empty()
                        && stack
                            .peek_rc()
                            .is_some_and(|peek| peek.as_item::<IntegerValueAvm2Item>().is_some())
                    {
                        stack.pop();
                    } else if switched_reg == -1 {
                        let mut borrowed = output_list.borrow_mut();
                        let should_remove = borrowed.items().last().is_some_and(|item| {
                            matches!(item, ffdec_graph::ir::Stmt::Push { value: Some(v), .. } | ffdec_graph::ir::Stmt::Expr(v) if matches!(v.kind, ffdec_graph::ir::ExprKind::Lit(ffdec_graph::ir::Lit::Int(..))))
                        });
                        if should_remove {
                            let len = borrowed.len();
                            borrowed.remove_at(len - 1);
                        }
                    }
                }
                return Some(jump_target);
            }
        }
        Some(part.clone())
    }

    /// Java `isPartEmpty`.
    pub(super) fn is_part_empty_avm2(&self, part: &GraphPartRef) -> bool {
        let (start, end, next_len) = {
            let borrowed = part.borrow();
            (borrowed.start, borrowed.end, borrowed.next_parts.len())
        };
        if next_len > 1 {
            return false;
        }
        if start < 0 {
            return false;
        }
        for ip in start..=end {
            let ignorable = {
                let code = self.code.borrow();
                code.code
                    .get(usize::try_from(ip).unwrap_or(usize::MAX))
                    .is_some_and(|ins| {
                        is_opcode(ins, avm2_instructions::DebugLine)
                            || is_opcode(ins, avm2_instructions::Jump)
                    })
            };
            if !ignorable {
                return false;
            }
        }
        true
    }

    /// Java `checkGraph` (body past the target search
    /// is commented out upstream; preserved as the
    /// search loop).
    pub(super) fn check_graph_avm2(&self, graph: &GraphContext, all_blocks: &[GraphPartRef]) {
        let Some(body) = &self.body else {
            return;
        };
        for exception in &body.exceptions {
            let target_pos = {
                let code = self.code.borrow();
                code.adr2pos(i64::from(exception.target_offset))
                    .unwrap_or(-1)
            };
            let target_part = search_part(graph, target_pos, all_blocks);
            let _ = target_part;
            // The throw-part wiring below is commented
            // out upstream.
        }
    }
}

impl Avm2Graph {
    /// Java `checkPartWithOutput` hook body (cell
    /// downcast, then the impl with live output).
    pub(super) fn check_part_with_output_hook(
        _cx: &mut PrintCx<'_>,
        output: &StmtList,
        stack: &mut TranslateStack,
        local_data: &std::rc::Rc<std::cell::RefCell<dyn BaseLocalData>>,
        prev: Option<&GraphPartRef>,
        part: &GraphPartRef,
    ) -> Option<GraphPartRef> {
        let borrowed = local_data.borrow();
        let data = borrowed.as_any().downcast_ref::<Avm2LocalData>()?;
        Self::check_part_with_output_avm2(Some(output), stack, data, prev, part)
    }
}
