// SPDX-License-Identifier: LGPL-3.0-or-later
//! `getIgnoredSwitches` split of `AVM2Graph`
//! (finally-kind detection; see `before_loops`).

use std::cell::RefCell;
use std::rc::Rc;

use crate::flash::abc::avm2::instructions::avm2_instructions;
use crate::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
use crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
use crate::flash::abc::avm2::model::throw_avm2_item::ThrowAvm2Item;
use crate::flash::abc::avm2_local_data::Avm2LocalData;
use crate::flash::base_local_data::BaseLocalData;
use crate::graph::graph::Graph;
use crate::graph::graph_part::{GraphPartRef, part_eq};
use crate::graph::scope_stack::ScopeStack;
use crate::graph::throw_state::ThrowState;
use crate::graph::translate_stack::TranslateStack;

use super::finally_switch_helpers::{
    find_all_pops, find_lookup_switch_with_get_local, get_real_refs, is_opcode, is_set_local_ins,
    set_local_register_id, stack_pos_after,
};
use super::{
    Avm2Graph, FINALLY_KIND_INLINED, FINALLY_KIND_REGISTER_BASED, FINALLY_KIND_STACK_BASED,
    FINALLY_KIND_UNKNOWN,
};

impl Avm2Graph {
    /// Java `getIgnoredSwitches`.
    #[expect(
        clippy::too_many_lines,
        clippy::cognitive_complexity,
        reason = "faithful port of the Java getIgnoredSwitches finally-kind detection"
    )]
    pub(super) fn get_ignored_switches_impl(
        &self,
        graph: &mut Graph,
        local_data: &mut Avm2LocalData,
        all_parts: &[GraphPartRef],
        throw_states: &[ThrowState],
    ) {
        let Some(body) = &self.body else {
            return;
        };
        for (index, exception) in body.exceptions.iter().enumerate() {
            let e = i32::try_from(index).unwrap_or(i32::MAX);
            if !is_finally_exception(exception) {
                continue;
            }
            let Some(handler_start) = local_data.finally_target_parts.get(&e).cloned() else {
                continue;
            };
            let mut handler_part = handler_start.clone();
            let mut finally_try_target_stack = TranslateStack::new(Some("try_target".to_string()));
            let mut local_data2 = Avm2LocalData::from_other(local_data);
            local_data2.local_scope_stack = Rc::new(RefCell::new(ScopeStack::allowing_empty()));
            let cell2: Rc<RefCell<dyn BaseLocalData>> = Rc::new(RefCell::new(local_data2));

            let mut target_output: Vec<crate::graph::item_arena::ItemId> = Vec::new();
            let mut switched_reg: i32 = -1;
            let mut finally_kind = FINALLY_KIND_UNKNOWN;
            let mut finally_throw_push_byte: Option<i32> = None;
            let mut finally_part: Option<GraphPartRef>;
            loop {
                finally_part = handler_part.borrow().next_parts.first().cloned();
                let translated = graph.translate_part(
                    &mut target_output,
                    &cell2,
                    &handler_part,
                    &mut finally_try_target_stack,
                    0,
                    Some("try_target"),
                );
                if translated.is_err() {
                    target_output.clear();
                    break;
                }
                let next_parts_len = handler_part.borrow().next_parts.len();
                let can_enter_finally = part_eq(&handler_part, &handler_start)
                    || (next_parts_len == 1
                        && finally_part
                            .as_ref()
                            .is_some_and(|part| part.borrow().refs.len() > 1));
                if can_enter_finally
                    && finally_try_target_stack.size() == 1
                    && let Some(peeked) = finally_try_target_stack.peek_rc()
                    && let Some(int_item) = peeked.as_any().downcast_ref::<IntegerValueAvm2Item>()
                {
                    finally_kind = FINALLY_KIND_STACK_BASED;
                    finally_throw_push_byte = Some(int_item.value);
                    break;
                }
                if can_enter_finally
                    && target_output.len() >= 2
                    && let Some(last) = target_output.last().and_then(|id| {
                        crate::graph::item_arena::current_arena().and_then(|arena| {
                            arena
                                .borrow()
                                .get(*id)
                                .as_any()
                                .downcast_ref::<SetLocalAvm2Item>()
                                .map(crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item::arena_copy)
                        })
                    })
                    && target_output
                        .get(target_output.len() - 2)
                        .is_some_and(|id| {
                            crate::graph::item_arena::current_arena().is_some_and(|arena| {
                                arena
                                    .borrow()
                                    .get(*id)
                                    .as_any()
                                    .downcast_ref::<SetLocalAvm2Item>()
                                    .is_some()
                            })
                        })
                    && last.get_value().is_some_and(|__value_id| {
                        crate::graph::item_arena::with_item(__value_id, |value| {
                            value
                                .as_any()
                                .downcast_ref::<IntegerValueAvm2Item>()
                                .is_some()
                        })
                        .unwrap_or(false)
                    })
                {
                    let int_value = last.get_value().map_or(0, |__value_id| {
                        crate::graph::item_arena::with_item(__value_id, |value| {
                            value
                                .as_any()
                                .downcast_ref::<IntegerValueAvm2Item>()
                                .map_or(0, |item| item.value)
                        })
                        .unwrap_or(0)
                    });
                    switched_reg = last.reg_index;
                    finally_throw_push_byte = Some(int_value);
                    finally_kind = FINALLY_KIND_REGISTER_BASED;
                    break;
                }
                if part_eq(&handler_part, &handler_start)
                    && target_output.last().is_some_and(|id| {
                        crate::graph::item_arena::current_arena().is_some_and(|arena| {
                            arena
                                .borrow()
                                .get(*id)
                                .as_any()
                                .downcast_ref::<ThrowAvm2Item>()
                                .is_some()
                        })
                    })
                {
                    finally_kind = FINALLY_KIND_INLINED;
                    break;
                }
                // Follow jumps within the handler prologue.
                let Some(current_finally_part) = &finally_part else {
                    break;
                };
                let handler_end = handler_part.borrow().end;
                let follows_jump = {
                    let code = self.code.borrow();
                    code.code
                        .get(usize::try_from(handler_end).unwrap_or(0))
                        .is_some_and(|ins| is_opcode(ins, avm2_instructions::Jump))
                };
                if handler_part.borrow().next_parts.len() != 1
                    || current_finally_part.borrow().refs.len() != 1
                    || part_eq(current_finally_part, &handler_start)
                    || !follows_jump
                {
                    break;
                }
                handler_part = current_finally_part.clone();
            }

            let mut default_push_byte: Option<i32> = None;
            let mut switch_part: Option<GraphPartRef> = None;
            if finally_kind == FINALLY_KIND_STACK_BASED
                && let Some(finally_part_ref) = &finally_part
            {
                // Search for a lookupswitch which first pops from the stack.
                let mut found_ips: Vec<i32> = Vec::new();
                let mut found_parts: Vec<GraphPartRef> = Vec::new();
                let stack_after = stack_pos_after(
                    local_data,
                    usize::try_from(handler_part.borrow().end).unwrap_or(0),
                );
                {
                    let code = self.code.borrow();
                    find_all_pops(
                        local_data,
                        &code.code,
                        stack_after,
                        finally_part_ref,
                        &mut found_ips,
                        &mut found_parts,
                        &mut Vec::new(),
                    );
                }
                let code_snapshot_for_scan: Vec<
                    crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction,
                > = self
                    .code
                    .borrow()
                    .code
                    .iter()
                    .map(crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction::dup)
                    .collect();
                switch_part = super::stack_switch_scan::scan_stack_based_switch(
                    graph,
                    &code_snapshot_for_scan,
                    local_data,
                    throw_states,
                    all_parts,
                    e,
                    &found_ips,
                    &found_parts,
                )
                .or(switch_part);
                let fin_end_ip = {
                    let code = self.code.borrow();
                    code.adr2pos_nearest(i64::from(exception.to_offset), true)
                        .unwrap_or(-1)
                        - 1
                };
                let mut prev_finally_end_part = graph.search_part(fin_end_ip, all_parts);
                if let Some(prev_part) = &prev_finally_end_part {
                    let (start, end) = {
                        let borrowed = prev_part.borrow();
                        (borrowed.start, borrowed.end)
                    };
                    for j in start..=end {
                        let code = self.code.borrow();
                        let Some(ins) = code.code.get(usize::try_from(j).unwrap_or(0)) else {
                            continue;
                        };
                        if is_opcode(ins, avm2_instructions::Nop) {
                            // empty
                        } else if is_opcode(ins, avm2_instructions::PushByte) {
                            default_push_byte = ins.operands.first().copied();
                            local_data.push_default_part.insert(e, prev_part.clone());
                        } else if is_opcode(ins, avm2_instructions::Jump) {
                            // empty
                        } else {
                            local_data.push_default_part.remove(&e);
                            default_push_byte = None;
                            break;
                        }
                    }
                }
                if default_push_byte.is_none()
                    && let Some(prev_part) = &prev_finally_end_part
                {
                    let end_is_jump = {
                        let code = self.code.borrow();
                        let end = prev_part.borrow().end;
                        code.code
                            .get(usize::try_from(end).unwrap_or(0))
                            .is_some_and(|ins| is_opcode(ins, avm2_instructions::Jump))
                    };
                    if end_is_jump {
                        let next = prev_part.borrow().next_parts.first().cloned();
                        if let Some(next_part) = next {
                            let (start, end, next_len, next_refs_len) = {
                                let borrowed = next_part.borrow();
                                let first_next_refs = borrowed
                                    .next_parts
                                    .first()
                                    .map_or(0, |part| part.borrow().refs.len());
                                (
                                    borrowed.start,
                                    borrowed.end,
                                    borrowed.next_parts.len(),
                                    first_next_refs,
                                )
                            };
                            if next_len == 1 && next_refs_len > 1 {
                                for j in start..=end {
                                    let code = self.code.borrow();
                                    let Some(ins) = code.code.get(usize::try_from(j).unwrap_or(0))
                                    else {
                                        continue;
                                    };
                                    if is_opcode(ins, avm2_instructions::Nop) {
                                        // empty
                                    } else if is_opcode(ins, avm2_instructions::PushByte) {
                                        default_push_byte = ins.operands.first().copied();
                                        local_data.push_default_part.insert(e, next_part.clone());
                                        break;
                                    } else {
                                        break;
                                    }
                                }
                            }
                            prev_finally_end_part = Some(next_part);
                        }
                    }
                }
                let _ = prev_finally_end_part;
            } else if finally_kind == FINALLY_KIND_REGISTER_BASED
                && let Some(finally_part_ref) = &finally_part
            {
                {
                    let code = self.code.borrow();
                    switch_part = find_lookup_switch_with_get_local(
                        &code.code,
                        switched_reg,
                        finally_part_ref,
                    );
                }
                let start_ip = {
                    let code = self.code.borrow();
                    code.adr2pos_nearest(i64::from(exception.from_offset), true)
                        .unwrap_or(-1)
                };
                if let Some(try_part) = graph.search_part(start_ip, all_parts) {
                    let try_part_refs = get_real_refs(&try_part);
                    if try_part_refs.len() == 1 {
                        let before_try_part = &try_part_refs[0];
                        if before_try_part.borrow().get_height() >= 2 {
                            let mut pos = before_try_part.borrow().end;
                            let part_start = before_try_part.borrow().start;
                            let part_end = before_try_part.borrow().end;
                            while part_start <= pos {
                                let (is_set_local, is_debug_line, register_at_end) = {
                                    let code = self.code.borrow();
                                    let at_pos = code.code.get(usize::try_from(pos).unwrap_or(0));
                                    let at_end =
                                        code.code.get(usize::try_from(part_end).unwrap_or(0));
                                    (
                                        at_pos.is_some_and(is_set_local_ins),
                                        at_pos.is_some_and(|ins| {
                                            is_opcode(ins, avm2_instructions::DebugLine)
                                        }),
                                        at_end.and_then(set_local_register_id),
                                    )
                                };
                                if is_set_local {
                                    if register_at_end == Some(switched_reg) && pos >= 1 {
                                        let prev_is_push_byte = {
                                            let code = self.code.borrow();
                                            code.code
                                                .get(usize::try_from(pos - 1).unwrap_or(0))
                                                .is_some_and(|ins| {
                                                    is_opcode(ins, avm2_instructions::PushByte)
                                                })
                                        };
                                        if prev_is_push_byte && switch_part.is_some() {
                                            let code = self.code.borrow();
                                            default_push_byte = code
                                                .code
                                                .get(usize::try_from(pos - 1).unwrap_or(0))
                                                .and_then(|ins| ins.operands.first().copied());
                                        }
                                    }
                                    break;
                                } else if is_debug_line {
                                    pos -= 1;
                                } else {
                                    break;
                                }
                            }
                        }
                    }
                }
            }
            {
                let code_snapshot: Vec<
                    crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction,
                > = self
                    .code
                    .borrow()
                    .code
                    .iter()
                    .map(crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction::dup)
                    .collect();
                super::finally_apply::apply_finally_switch(
                    graph,
                    local_data,
                    &code_snapshot,
                    e,
                    finally_kind,
                    switched_reg,
                    &handler_part,
                    &handler_start,
                    finally_part.as_ref(),
                    switch_part.as_ref(),
                    default_push_byte,
                    finally_throw_push_byte,
                );
            }
        }
    }
}
pub(super) fn is_finally_exception(exception: &ash_abc_core::structured::Exception) -> bool {
    exception.variable_name == 0 && exception.type_name == 0
}
