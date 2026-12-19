// SPDX-License-Identifier: LGPL-3.0-or-later
//! Part-check hooks split of `AVM2Graph`:
//! `checkPartWithOutput`, `checkPart`,
//! `isPartEmpty`, `checkGraph`.

use crate::flash::abc::avm2::instructions::avm2_instructions;
use crate::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
use crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
use crate::flash::abc::avm2_local_data::Avm2LocalData;
use crate::flash::base_local_data::BaseLocalData;
use crate::graph::graph::cmd_list::CmdList;
use crate::graph::graph_part::{GraphPartRef, part_eq};
use crate::graph::model::any_item::AnyItem;
use crate::graph::translate_stack::TranslateStack;

use super::Avm2Graph;
use super::finally_switch_helpers::is_opcode;

impl Avm2Graph {
    /// Java `finallyThrowParts.containsValue(part)` scan;
    /// part range hoisted out of the per-value borrow pair
    /// (FLEX-252).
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
    #[allow(
        clippy::unused_self,
        reason = "Java instance method over the graph parts"
    )]
    pub(super) fn check_part_impl(
        &self,
        _graph: &crate::graph::graph::Graph,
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
        // dominated reachability walks, FLEX-252). The
        // null-output impl never pushes, and `clear` guards
        // reuse anyway.
        thread_local! {
            static SCRATCH_STACK: std::cell::RefCell<TranslateStack> =
                std::cell::RefCell::new(TranslateStack::new(None));
        }
        SCRATCH_STACK.with(|cell| {
            let mut stack = cell.borrow_mut();
            stack.clear();
            self.check_part_with_output_impl(None, &mut stack, data, prev, part)
        })
    }

    /// Java `checkPartWithOutput` (output may be
    /// `None` from `checkPart`).
    #[allow(
        clippy::too_many_lines,
        clippy::unused_self,
        reason = "faithful port of the Java checkPartWithOutput body; Java instance method over the graph parts"
    )]
    pub(super) fn check_part_with_output_impl(
        &self,
        output: Option<&crate::ir::print_arena::StmtList>,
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
                        matches!(item, crate::ir::Stmt::AssignLocal { reg, .. } if *reg == switched_reg)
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
                            stack.push(Box::new(AnyItem::new()));
                        }
                        Some(part_ref) => {
                            if !part_eq(&part_ref, &jump_target) {
                                stack.push(Box::new(AnyItem::new()));
                            }
                        }
                    }
                }
                if let Some(output_list) = output {
                    if switched_reg == -1
                        && !stack.is_empty()
                        && stack.peek().is_some_and(|peek| {
                            peek.as_any()
                                .downcast_ref::<IntegerValueAvm2Item>()
                                .is_some()
                        })
                    {
                        stack.pop();
                    } else if switched_reg == -1 {
                        let mut borrowed = output_list.borrow_mut();
                        let should_remove = borrowed.items().last().is_some_and(|item| {
                            matches!(item, crate::ir::Stmt::Push { value: Some(v), .. } | crate::ir::Stmt::Expr(v) if matches!(v.kind, crate::ir::ExprKind::Lit(crate::ir::Lit::Int(..))))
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
    pub(super) fn is_part_empty_impl(&self, part: &GraphPartRef) -> bool {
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
    pub(super) fn check_graph_impl(
        &self,
        graph: &crate::graph::graph::Graph,
        all_blocks: &[GraphPartRef],
    ) {
        let Some(body) = &self.body else {
            return;
        };
        for exception in &body.exceptions {
            let target_pos = {
                let code = self.code.borrow();
                code.adr2pos(i64::from(exception.target_offset))
                    .unwrap_or(-1)
            };
            let target_part = graph.search_part(target_pos, all_blocks);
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
        &self,
        _cx: &mut crate::graph::graph::print_state::PrintCx<'_>,
        output: &crate::ir::print_arena::StmtList,
        stack: &mut TranslateStack,
        local_data: &std::rc::Rc<std::cell::RefCell<dyn BaseLocalData>>,
        prev: Option<&GraphPartRef>,
        part: &GraphPartRef,
    ) -> Option<GraphPartRef> {
        let borrowed = local_data.borrow();
        let data = borrowed.as_any().downcast_ref::<Avm2LocalData>()?;
        self.check_part_with_output_impl(Some(output), stack, data, prev, part)
    }
}
