// SPDX-License-Identifier: LGPL-3.0-or-later
//! Stack-based finally-switch scan split of
//! `getIgnoredSwitches` (the `foundIps` loop).

use crate::flash::abc::avm2::graph::avm2_graph::local_regs_usage::{
    WalkLocalRegsUsageInputs, WalkLocalRegsUsageOutputs,
};
use std::collections::HashSet;

use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::avm2_instructions;
use crate::flash::abc::avm2_local_data::Avm2LocalData;
use crate::graph::graph::GraphContext;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::throw_state::ThrowState;

use super::finally_switch_search::{
    find_finally_selector_switch, is_opcode, is_set_local_ins, set_local_register_id, stack_pos,
};
use super::local_regs_usage::walk_local_regs_usage;
use crate::graph::graph::make_graph::search_part;

/// Arguments for [`scan_stack_based_switch`].
pub(super) struct ScanStackBasedSwitchInputs<'a> {
    pub graph: &'a GraphContext,
    pub code: &'a [Avm2Instruction],
    pub local_data: &'a mut Avm2LocalData,
    pub throw_states: &'a [ThrowState],
    pub all_parts: &'a [GraphPartRef],
    pub e: i32,
    pub found_ips: &'a [i32],
    pub found_parts: &'a [GraphPartRef],
}

/// Pop-branch phase of [`scan_stack_based_switch`]:
/// walks back from the pop looking for a lookupswitch,
/// following single-ref parts.
fn scan_pop_for_lookup(
    graph: &GraphContext,
    code: &[Avm2Instruction],
    all_parts: &[GraphPartRef],
    mut ip: i32,
    mut pop_part: GraphPartRef,
) -> (bool, Option<GraphPartRef>) {
    'empty: loop {
        let pop_start = pop_part.borrow().start;
        let mut j = ip;
        while j >= pop_start {
            let (is_lookup, is_label, operand0) = {
                match code.get(usize::try_from(j).unwrap_or(0)) {
                    Some(ins) => (
                        is_opcode(ins, avm2_instructions::LookupSwitch),
                        is_opcode(ins, avm2_instructions::Label),
                        ins.operands.first().copied(),
                    ),
                    None => (false, false, None),
                }
            };
            let _ = operand0;
            if is_lookup {
                return (true, search_part(graph, j, all_parts));
            } else if !is_label {
                // Java sets isEmpty=false, then breaks
                // (assignment is dead upstream).
                break 'empty;
            }
            j -= 1;
        }
        let refs = pop_part.borrow().refs.clone();
        if refs.len() == 1 {
            pop_part = refs[0].clone();
            ip = pop_part.borrow().end;
        } else {
            break;
        }
    }
    (false, None)
}

/// Scans found pop/setlocal ips for the finally
/// dispatch switch (Java `loopFound` block).
#[must_use]
pub(super) fn scan_stack_based_switch(args: ScanStackBasedSwitchInputs) -> Option<GraphPartRef> {
    let ScanStackBasedSwitchInputs {
        graph,
        code,
        local_data,
        throw_states,
        all_parts,
        e,
        found_ips,
        found_parts,
    } = args;
    let mut switch_part: Option<GraphPartRef> = None;
    'found: for i in 0..found_ips.len() {
        let ip = found_ips[i];
        let ins_is_lookup;
        let ins_is_set_local;
        let ins_is_pop;
        {
            let Some(ins) = code.get(usize::try_from(ip).unwrap_or(0)) else {
                continue;
            };
            ins_is_lookup = is_opcode(ins, avm2_instructions::LookupSwitch);
            ins_is_set_local = is_set_local_ins(ins);
            ins_is_pop = is_opcode(ins, avm2_instructions::Pop);
        }
        if ins_is_lookup {
            switch_part = Some(found_parts[i].clone());
        } else if ins_is_set_local {
            // A nested try at the start of finally saves the
            // selector before any other instruction consumes it.
            let (register, save_part) = {
                let register = code
                    .get(usize::try_from(ip).unwrap_or(0))
                    .and_then(set_local_register_id)
                    .unwrap_or(-1);
                (register, found_parts[i].clone())
            };
            let mut usages: HashSet<i32> = HashSet::new();
            {
                let mut visited: Vec<GraphPartRef> = Vec::new();
                walk_local_regs_usage(
                    &WalkLocalRegsUsageInputs {
                        code,
                        throw_states,
                        local_data,
                        start_part: &save_part,
                        part: &save_part,
                        ip: ip + 1,
                        search_reg_id: register,
                    },
                    &mut WalkLocalRegsUsageOutputs {
                        get_local_pos: &mut usages,
                        visited: &mut visited,
                    },
                );
            }
            if usages.len() == 1 {
                let usage_ip = usages.iter().next().copied().unwrap_or(-1);
                let candidate =
                    { find_finally_selector_switch(graph, code, usage_ip, register, all_parts) };
                if let Some(candidate) = candidate
                    && stack_pos(local_data, usize::try_from(ip).unwrap_or(0))
                        == stack_pos(
                            local_data,
                            usize::try_from(candidate.borrow().end).unwrap_or(0),
                        )
                {
                    switch_part = Some(candidate);
                }
            }
        } else if ins_is_pop {
            // In swftools try..finally, there is dup before
            // lookupswitch and pop in its branches.
            let Some(pop_part) = search_part(graph, ip, all_parts) else {
                continue;
            };
            let (found_lookup, found_part) =
                scan_pop_for_lookup(graph, code, all_parts, ip - 1, pop_part);
            if found_lookup {
                switch_part = found_part;
                local_data.finally_indices_with_double_push.insert(e);
                break 'found;
            }
        }
    }

    switch_part
}
