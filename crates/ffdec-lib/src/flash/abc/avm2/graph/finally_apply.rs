// SPDX-License-Identifier: LGPL-3.0-or-later
//! Finally-switch application split of
//! `getIgnoredSwitches` (records kinds/parts/jumps
//! once a switch part is found).

use crate::flash::abc::avm2::instructions::avm2_instructions;
use crate::flash::abc::avm2_local_data::Avm2LocalData;
use crate::graph::GraphContext;
use crate::graph::graph_part::{GraphPartRef, part_eq};

use super::FINALLY_KIND_UNKNOWN;
use super::finally_switch_search::{
    get_real_refs, is_opcode, is_set_local_ins, set_local_register_id,
};
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::graph::reachability::reachability_plumbing::invalidate_reachability_cache;

/// Arguments for [`apply_finally_switch`].
/// Read-only inputs of [`apply_finally_switch_parts`].
pub(super) struct ApplyFinallySwitchInputs<'a> {
    pub code: &'a [Avm2Instruction],
    pub e: i32,
    pub switched_reg: i32,
    pub finally_part: Option<&'a GraphPartRef>,
    pub switch_part: Option<&'a GraphPartRef>,
    pub default_push_byte: Option<i32>,
    pub finally_throw_push_byte: Option<i32>,
}

/// Mutable outputs of [`apply_finally_switch_parts`].
pub(super) struct ApplyFinallySwitchOutputs<'a> {
    pub local_data: &'a mut Avm2LocalData,
}

/// Applies a detected finally switch (Java tail of
/// the `getIgnoredSwitches` loop body).
pub(super) fn apply_finally_switch(
    graph: &mut GraphContext,
    inputs: &ApplyFinallySwitchInputs<'_>,
    outputs: &mut ApplyFinallySwitchOutputs<'_>,
    finally_kind: i32,
    handler_part: &GraphPartRef,
    handler_start: &GraphPartRef,
) {
    outputs.local_data.finally_kinds.insert(
        inputs.e,
        if inputs.switch_part.is_none() && !part_eq(handler_part, handler_start) {
            FINALLY_KIND_UNKNOWN
        } else {
            finally_kind
        },
    );
    outputs
        .local_data
        .switched_regs
        .insert(inputs.e, inputs.switched_reg);
    apply_finally_switch_parts(graph, inputs, outputs);
}

/// Switch/finally recording of
/// [`apply_finally_switch`].
fn apply_finally_switch_parts(
    graph: &mut GraphContext,
    inputs: &ApplyFinallySwitchInputs<'_>,
    outputs: &mut ApplyFinallySwitchOutputs<'_>,
) {
    let code = inputs.code;
    let e = inputs.e;
    let switched_reg = inputs.switched_reg;
    let finally_part = inputs.finally_part;
    let switch_part = inputs.switch_part;
    let default_push_byte = inputs.default_push_byte;
    let finally_throw_push_byte = inputs.finally_throw_push_byte;
    let local_data = &mut *outputs.local_data;

    if let (Some(switch_part_ref), Some(finally_part_ref)) = (switch_part, finally_part) {
        local_data
            .finally_body_parts
            .insert(e, finally_part_ref.clone());
        put_default_way(local_data, switch_part_ref.clone(), default_push_byte);

        if let Some(default_byte) = default_push_byte {
            let next_parts = switch_part_ref.borrow().next_parts.clone();
            if !next_parts.is_empty() {
                let default_part = if default_byte < 0
                    || default_byte > i32::try_from(next_parts.len()).unwrap_or(i32::MAX) - 2
                {
                    next_parts[0].clone()
                } else {
                    let index = usize::try_from(1 + default_byte).unwrap_or(0);
                    next_parts
                        .get(index)
                        .cloned()
                        .unwrap_or_else(|| next_parts[0].clone())
                };
                local_data.default_parts.insert(e, default_part);
            }
        }
        if let Some(throw_byte) = finally_throw_push_byte {
            let next_parts = switch_part_ref.borrow().next_parts.clone();
            if !next_parts.is_empty() {
                let throw_part = if throw_byte < 0
                    || throw_byte > i32::try_from(next_parts.len()).unwrap_or(i32::MAX) - 2
                {
                    next_parts[0].clone()
                } else {
                    let index = usize::try_from(1 + throw_byte).unwrap_or(0);
                    next_parts
                        .get(index)
                        .cloned()
                        .unwrap_or_else(|| next_parts[0].clone())
                };
                local_data.finally_throw_parts.insert(e, throw_part);
                invalidate_reachability_cache(graph);
            }
        }

        apply_finally_refs(
            local_data,
            code,
            e,
            switched_reg,
            switch_part_ref,
            finally_part_ref,
        );
        local_data
            .ignored_switches
            .insert(e, switch_part_ref.clone());
    }
}

/// Finally-reference walks of
/// [`apply_finally_switch_parts`].
fn apply_finally_refs(
    local_data: &mut Avm2LocalData,
    code: &[Avm2Instruction],
    e: i32,
    switched_reg: i32,
    switch_part_ref: &GraphPartRef,
    finally_part_ref: &GraphPartRef,
) {
    for reference in finally_part_ref.borrow().refs.clone() {
        if reference.borrow().start < 0 {
            continue;
        }
        let mut rr = reference.clone();
        let mut needs_prev = true;
        loop {
            let (rr_start, rr_end) = {
                let borrowed = rr.borrow();
                (borrowed.start, borrowed.end)
            };
            let mut ip = rr_end;
            while ip >= rr_start {
                let Some(ins) = code.get(usize::try_from(ip).unwrap_or(0)) else {
                    break;
                };
                if is_opcode(ins, avm2_instructions::Jump) {
                    // continue
                } else if is_opcode(ins, avm2_instructions::PushByte) {
                    let val = ins.operands.first().copied().unwrap_or(0);
                    let next_parts = switch_part_ref.borrow().next_parts.clone();
                    if !next_parts.is_empty() {
                        let branch = if val < 0
                            || val > i32::try_from(next_parts.len()).unwrap_or(i32::MAX) - 2
                        {
                            next_parts[0].clone()
                        } else {
                            let index = usize::try_from(1 + val).unwrap_or(0);
                            next_parts
                                .get(index)
                                .cloned()
                                .unwrap_or_else(|| next_parts[0].clone())
                        };
                        local_data.put_finally_jump(rr.clone(), branch);
                    }
                    put_finally_jump_index(local_data, rr.clone(), e);
                    needs_prev = false;
                    break;
                } else if (is_set_local_ins(ins)
                    && set_local_register_id(ins) == Some(switched_reg))
                    || is_opcode(ins, avm2_instructions::CoerceA)
                {
                    // ignore
                } else {
                    needs_prev = false;
                    break;
                }
                ip -= 1;
            }
            if needs_prev {
                let prevs = get_real_refs(&rr);
                if prevs.len() == 1 {
                    rr = prevs[0].clone();
                } else {
                    break;
                }
            } else {
                break;
            }
        }
    }
}

fn put_default_way(local_data: &mut Avm2LocalData, part: GraphPartRef, value: Option<i32>) {
    if let Some(existing) = local_data
        .default_ways
        .iter_mut()
        .find(|(existing_part, _)| part_eq(existing_part, &part))
    {
        existing.1 = value;
    } else {
        local_data.default_ways.push((part, value));
    }
}

fn put_finally_jump_index(local_data: &mut Avm2LocalData, part: GraphPartRef, index: i32) {
    if let Some(existing) = local_data
        .finally_jumps_to_finally_index
        .iter_mut()
        .find(|(existing_part, _)| part_eq(existing_part, &part))
    {
        existing.1 = index;
    } else {
        local_data
            .finally_jumps_to_finally_index
            .push((part, index));
    }
}

pub(super) fn is_finally_exception(exception: &ash_abc_core::structured::Exception) -> bool {
    exception.variable_name == 0 && exception.type_name == 0
}

use super::Avm2Graph;
use crate::graph::structure::make_graph::search_part;

impl Avm2Graph {
    pub(super) fn scan_prev_finally_default(
        &self,
        graph: &GraphContext,
        local_data: &mut Avm2LocalData,
        e: i32,
        exception: &ash_abc_core::structured::Exception,
        all_parts: &[GraphPartRef],
        default_push_byte: &mut Option<i32>,
    ) {
        let fin_end_ip = {
            let code = self.code.borrow();
            code.adr2pos_nearest(i64::from(exception.to_offset), true)
                .unwrap_or(-1)
                - 1
        };
        let mut prev_finally_end_part = search_part(graph, fin_end_ip, all_parts);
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
                    *default_push_byte = ins.operands.first().copied();
                    local_data.push_default_part.insert(e, prev_part.clone());
                } else if is_opcode(ins, avm2_instructions::Jump) {
                    // empty
                } else {
                    local_data.push_default_part.remove(&e);
                    *default_push_byte = None;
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
                            let Some(ins) = code.code.get(usize::try_from(j).unwrap_or(0)) else {
                                continue;
                            };
                            if is_opcode(ins, avm2_instructions::Nop) {
                                // empty
                            } else if is_opcode(ins, avm2_instructions::PushByte) {
                                *default_push_byte = ins.operands.first().copied();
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
    }
}
