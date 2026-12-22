// SPDX-License-Identifier: LGPL-3.0-or-later
//! Finally-switch application split of
//! `getIgnoredSwitches` (records kinds/parts/jumps
//! once a switch part is found).

use crate::flash::abc::avm2::instructions::avm2_instructions;
use crate::flash::abc::avm2_local_data::Avm2LocalData;
use crate::graph::graph::GraphContext;
use crate::graph::graph_part::{GraphPartRef, part_eq};

use super::FINALLY_KIND_UNKNOWN;
use super::finally_switch_helpers::{
    get_real_refs, is_opcode, is_set_local_ins, set_local_register_id,
};
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::graph::graph::reachability_plumbing::invalidate_reachability_cache;

/// Applies a detected finally switch (Java tail of
/// the `getIgnoredSwitches` loop body).
#[expect(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    reason = "threaded values cross call layers unchanged; no bundle covers this working set"
)]
pub(super) fn apply_finally_switch(
    graph: &mut GraphContext,
    local_data: &mut Avm2LocalData,
    code: &[Avm2Instruction],
    e: i32,
    finally_kind: i32,
    switched_reg: i32,
    handler_part: &GraphPartRef,
    handler_start: &GraphPartRef,
    finally_part: Option<&GraphPartRef>,
    switch_part: Option<&GraphPartRef>,
    default_push_byte: Option<i32>,
    finally_throw_push_byte: Option<i32>,
) {
    local_data.finally_kinds.insert(
        e,
        if switch_part.is_none() && !part_eq(handler_part, handler_start) {
            FINALLY_KIND_UNKNOWN
        } else {
            finally_kind
        },
    );
    local_data.switched_regs.insert(e, switched_reg);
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
        local_data
            .ignored_switches
            .insert(e, switch_part_ref.clone());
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
