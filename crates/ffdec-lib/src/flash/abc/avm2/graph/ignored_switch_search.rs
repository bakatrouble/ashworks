// SPDX-License-Identifier: LGPL-3.0-or-later
//! Per-exception/handler/search helpers of
//! `get_ignored_switches_impl` (split for the layout
//! limit).

use ash_abc_core::structured::Exception;
use std::cell::RefCell;
use std::rc::Rc;

use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::avm2_instructions;
use crate::flash::abc::avm2::model::throw_avm2_item::ThrowAvm2Item;
use crate::flash::abc::avm2_local_data::Avm2LocalData;
use crate::flash::base_local_data::BaseLocalData;
use crate::graph::graph_part::{GraphPartRef, part_eq};
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::current_arena;
use crate::graph::scope_stack::ScopeStack;
use crate::graph::throw_state::ThrowState;
use crate::graph::translate_stack::TranslateStack;
use crate::graph::{
    GraphContext, structure::make_graph::search_part, structure::translate_part::translate_part,
};

use super::Avm2Graph;
use super::FINALLY_KIND_INLINED;
use super::FINALLY_KIND_REGISTER_BASED;
use super::FINALLY_KIND_STACK_BASED;
use super::FINALLY_KIND_UNKNOWN;
use super::finally_switch_search::{
    find_all_pops, find_lookup_switch_with_get_local, get_real_refs, is_opcode, is_set_local_ins,
    set_local_register_id, stack_pos_after,
};
use super::ignored_switches::get_ignored_probe;

impl Avm2Graph {
    /// Per-exception ignored-switch handling.
    pub(super) fn get_ignored_one(
        &self,
        graph: &mut GraphContext,
        local_data: &mut Avm2LocalData,
        all_parts: &[GraphPartRef],
        throw_states: &[ThrowState],
        e: i32,
        exception: &Exception,
    ) {
        let Some(handler_start) = local_data.finally_target_parts.get(&e).cloned() else {
            return;
        };
        let IgnoredHandler {
            switched_reg,
            finally_kind,
            finally_throw_push_byte,
            finally_part,
            handler_part,
        } = self.get_ignored_handler(graph, local_data, &handler_start);
        let (switch_part, default_push_byte) = self.get_ignored_search(
            &mut *graph,
            &IgnoredSearchInputs {
                all_parts,
                throw_states,
                e,
                exception,
                finally_kind,
                switched_reg,
                handler_part: &handler_part,
                finally_part: &finally_part,
            },
            &mut IgnoredSearchOutputs {
                local_data: &mut *local_data,
            },
        );
        {
            let code_snapshot: Vec<Avm2Instruction> = self
                .code
                .borrow()
                .code
                .iter()
                .map(Avm2Instruction::dup)
                .collect();
            super::finally_apply::apply_finally_switch(
                graph,
                &super::finally_apply::ApplyFinallySwitchInputs {
                    code: &code_snapshot,
                    e,
                    switched_reg,
                    finally_part: finally_part.as_ref(),
                    switch_part: switch_part.as_ref(),
                    default_push_byte,
                    finally_throw_push_byte,
                },
                &mut super::finally_apply::ApplyFinallySwitchOutputs { local_data },
                finally_kind,
                &handler_part,
                &handler_start,
            );
        }
    }

    /// Handler translate loop of
    /// [`Self::get_ignored_one`].
    pub(super) fn get_ignored_handler(
        &self,
        graph: &mut GraphContext,
        local_data: &Avm2LocalData,
        handler_start: &GraphPartRef,
    ) -> IgnoredHandler {
        let mut handler_part = handler_start.clone();
        let mut finally_try_target_stack = TranslateStack::new(Some("try_target".to_string()));
        let mut local_data2 = Avm2LocalData::from_other(local_data);
        local_data2.local_scope_stack = Rc::new(RefCell::new(ScopeStack::allowing_empty()));
        let cell2: Rc<RefCell<dyn BaseLocalData>> = Rc::new(RefCell::new(local_data2));

        let mut target_output: Vec<ItemId> = Vec::new();
        let mut switched_reg: i32 = -1;
        let mut finally_kind = FINALLY_KIND_UNKNOWN;
        let mut finally_throw_push_byte: Option<i32> = None;
        let mut finally_part: Option<GraphPartRef>;
        loop {
            finally_part = handler_part.borrow().next_parts.first().cloned();
            let translated = translate_part(
                graph,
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
            if let Some((kind, reg, byte)) = get_ignored_probe(
                &handler_part,
                handler_start,
                finally_part.as_ref(),
                &target_output,
                &mut finally_try_target_stack,
            ) {
                finally_kind = kind;
                if let Some(reg) = reg {
                    switched_reg = reg;
                }
                if let Some(byte) = byte {
                    finally_throw_push_byte = Some(byte);
                }
                break;
            }
            if part_eq(&handler_part, handler_start)
                && target_output.last().is_some_and(|id| {
                    current_arena().is_some_and(|arena| {
                        arena.borrow().get(*id).as_item::<ThrowAvm2Item>().is_some()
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
                || part_eq(current_finally_part, handler_start)
                || !follows_jump
            {
                break;
            }
            handler_part = current_finally_part.clone();
        }

        IgnoredHandler {
            switched_reg,
            finally_kind,
            finally_throw_push_byte,
            finally_part,
            handler_part,
        }
    }

    /// Switch search of [`Self::get_ignored_one`].
    pub(super) fn get_ignored_search(
        &self,
        graph: &mut GraphContext,
        inputs: &IgnoredSearchInputs<'_>,
        outputs: &mut IgnoredSearchOutputs<'_>,
    ) -> (Option<GraphPartRef>, Option<i32>) {
        let all_parts = inputs.all_parts;
        let throw_states = inputs.throw_states;
        let e = inputs.e;
        let exception = inputs.exception;
        let finally_kind = inputs.finally_kind;
        let switched_reg = inputs.switched_reg;
        let handler_part = inputs.handler_part;
        let finally_part = inputs.finally_part;
        let local_data = &mut *outputs.local_data;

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
            let code_snapshot_for_scan: Vec<Avm2Instruction> = self
                .code
                .borrow()
                .code
                .iter()
                .map(Avm2Instruction::dup)
                .collect();
            switch_part = super::stack_switch_scan::scan_stack_based_switch(
                super::stack_switch_scan::ScanStackBasedSwitchInputs {
                    graph,
                    code: &code_snapshot_for_scan,
                    local_data,
                    throw_states,
                    all_parts,
                    e,
                    found_ips: &found_ips,
                    found_parts: &found_parts,
                },
            )
            .or(switch_part);
            self.scan_prev_finally_default(
                graph,
                local_data,
                e,
                exception,
                all_parts,
                &mut default_push_byte,
            );
        } else if finally_kind == FINALLY_KIND_REGISTER_BASED
            && let Some(finally_part_ref) = &finally_part
        {
            let (found_switch, found_byte) = self.get_ignored_search_register(
                graph,
                all_parts,
                exception,
                switched_reg,
                finally_part_ref,
            );
            switch_part = found_switch;
            default_push_byte = found_byte;
        }
        (switch_part, default_push_byte)
    }

    /// Register-based switch search of
    /// [`Self::get_ignored_search`].
    fn get_ignored_search_register(
        &self,
        graph: &mut GraphContext,
        all_parts: &[GraphPartRef],
        exception: &Exception,
        switched_reg: i32,
        finally_part_ref: &GraphPartRef,
    ) -> (Option<GraphPartRef>, Option<i32>) {
        let mut default_push_byte: Option<i32> = None;
        let switch_part = {
            let code = self.code.borrow();
            find_lookup_switch_with_get_local(&code.code, switched_reg, finally_part_ref)
        };
        let start_ip = {
            let code = self.code.borrow();
            code.adr2pos_nearest(i64::from(exception.from_offset), true)
                .unwrap_or(-1)
        };
        if let Some(try_part) = search_part(graph, start_ip, all_parts) {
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
                            let at_end = code.code.get(usize::try_from(part_end).unwrap_or(0));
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
        (switch_part, default_push_byte)
    }
}

/// Handler outcome of [`Avm2Graph::get_ignored_handler`].
pub(super) struct IgnoredHandler {
    pub(super) switched_reg: i32,
    pub(super) finally_kind: i32,
    pub(super) finally_throw_push_byte: Option<i32>,
    pub(super) finally_part: Option<GraphPartRef>,
    pub(super) handler_part: GraphPartRef,
}

/// Arguments for [`Avm2Graph::get_ignored_search`].
/// Read-only inputs of [`get_ignored_search`].
pub(super) struct IgnoredSearchInputs<'a> {
    pub(super) all_parts: &'a [GraphPartRef],
    pub(super) throw_states: &'a [ThrowState],
    pub(super) e: i32,
    pub(super) exception: &'a Exception,
    pub(super) finally_kind: i32,
    pub(super) switched_reg: i32,
    pub(super) handler_part: &'a GraphPartRef,
    pub(super) finally_part: &'a Option<GraphPartRef>,
}

/// Mutable outputs of [`get_ignored_search`].
pub(super) struct IgnoredSearchOutputs<'a> {
    pub(super) local_data: &'a mut Avm2LocalData,
}
