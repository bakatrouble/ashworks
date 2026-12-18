// SPDX-License-Identifier: LGPL-3.0-or-later
//! Switch-tail hooks split of `AVM2Graph`:
//! `checkSwitch`, `partIsSwitch`,
//! `getIndependentSwitchCaseTail` and its
//! lookupswitch-target helpers.

use crate::flash::abc::avm2::instructions::avm2_instructions;
use crate::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
use crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
use crate::flash::abc::avm2_local_data::Avm2LocalData;
use crate::graph::graph::cmd_list::CmdList;
use crate::graph::graph_part::{GraphPartRef, part_eq};
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::switch_item::SwitchItem;

use super::Avm2Graph;
use super::finally_switch_helpers::is_opcode;

fn state_of(states: &[(GraphPartRef, i32)], part: &GraphPartRef) -> i32 {
    states
        .iter()
        .find(|(candidate, _)| part_eq(candidate, part))
        .map_or(0, |(_, state)| *state)
}

#[allow(dead_code, reason = "consumed by the check port (next slice)")]
impl Avm2Graph {
    /// Instruction IP of an item (Java
    /// `InstructionDefinition.getItemIp`).
    pub(super) fn get_item_ip(&self, item: &dyn GraphTargetItem) -> i32 {
        let Some(src) = item.base().src.clone() else {
            return -1;
        };
        self.code.borrow().adr2pos(src.get_address()).unwrap_or(-1)
    }

    /// Java `checkSwitch`.
    pub(super) fn check_switch_impl(
        &self,
        local_data: &Avm2LocalData,
        switch_item: &mut SwitchItem,
        other_sides: &[Box<dyn GraphTargetItem>],
        output: &CmdList,
    ) {
        let mut borrowed = output.borrow_mut();
        if borrowed.is_empty() {
            return;
        }
        let Some(set_local) = borrowed
            .items()
            .last()
            .and_then(|item| item.as_any().downcast_ref::<SetLocalAvm2Item>())
            .cloned()
        else {
            return;
        };
        let set_local_ip = self.get_item_ip(&set_local);
        let mut all_usages: crate::graph::fast_hasher::FastHashSet<i32> =
            local_data.get_set_local_usages(set_local_ip);
        let mut is_other_side_reg = false;
        for other_side in other_sides {
            let Some(other_log) = other_side.as_any().downcast_ref::<LocalRegAvm2Item>() else {
                continue;
            };
            if other_log.reg_index != set_local.reg_index {
                break;
            }
            let get_local_ip = self.get_item_ip(other_log);
            all_usages.remove(&get_local_ip);
            is_other_side_reg = true;
        }
        if !is_other_side_reg {
            return;
        }
        if all_usages.is_empty() {
            let len = borrowed.len();
            borrowed.remove_at(len - 1);
            if let Some(value) = set_local.get_value() {
                switch_item.switched_object = value.clone_box();
            }
        }
    }

    /// Java `partIsSwitch`.
    pub(super) fn part_is_switch_impl(&self, part: &GraphPartRef) -> bool {
        let (end, code_len) = {
            let borrowed = part.borrow();
            (borrowed.end, self.code.borrow().code.len())
        };
        if end < 0 || end >= i32::try_from(code_len).unwrap_or(i32::MAX) {
            return false;
        }
        let code = self.code.borrow();
        code.code
            .get(usize::try_from(end).unwrap_or(0))
            .is_some_and(|ins| is_opcode(ins, avm2_instructions::LookupSwitch))
    }

    /// Java `getIndependentSwitchCaseTail`.
    pub(super) fn get_independent_switch_case_tail_impl(
        &self,
        cases: &[GraphPartRef],
        loops_empty: bool,
        throw_states_empty: bool,
    ) -> Option<GraphPartRef> {
        if cases.is_empty() || !loops_empty || !throw_states_empty {
            return None;
        }
        let target = self.get_index_lookup_switch_target(&cases[0])?;
        for entry in cases {
            if !self
                .get_index_lookup_switch_target(entry)
                .is_some_and(|found| part_eq(&found, &target))
            {
                return None;
            }
            let mut part = entry.clone();
            let mut guard: Vec<GraphPartRef> = Vec::new();
            while !part_eq(&part, &target) {
                if crate::graph::graph_part::contains_part(&guard, &part) {
                    return None;
                }
                guard.push(part.clone());
                let next = part.borrow().next_parts.first().cloned()?;
                part = next;
                if !part_eq(&part, &target) && cases.iter().any(|case| part_eq(case, &part)) {
                    // A body falling through another case
                    // still needs ordering.
                    return None;
                }
            }
        }
        Some(target)
    }

    /// Java `getLinearLookupSwitchTarget`.
    pub(super) fn get_linear_lookup_switch_target(
        &self,
        part: &GraphPartRef,
    ) -> Option<GraphPartRef> {
        let mut current = part.clone();
        let mut visited: Vec<GraphPartRef> = Vec::new();
        while !crate::graph::graph_part::contains_part(&visited, &current) {
            visited.push(current.clone());
            if self.part_is_switch_impl(&current) {
                return Some(current);
            }
            let next_parts = current.borrow().next_parts.clone();
            if next_parts.len() != 1 {
                return None;
            }
            current = next_parts[0].clone();
        }
        None
    }

    /// Java `getIndexLookupSwitchTarget`: finds a
    /// lookup reached by pushing just one integer
    /// dispatch index.
    pub(super) fn get_index_lookup_switch_target(
        &self,
        part: &GraphPartRef,
    ) -> Option<GraphPartRef> {
        let mut current = part.clone();
        let mut visited: Vec<GraphPartRef> = Vec::new();
        let mut pushed = false;
        while !crate::graph::graph_part::contains_part(&visited, &current) {
            visited.push(current.clone());
            let (start, end, next_parts) = {
                let borrowed = current.borrow();
                (borrowed.start, borrowed.end, borrowed.next_parts.clone())
            };
            let code_len = i32::try_from(self.code.borrow().code.len()).unwrap_or(i32::MAX);
            if start < 0 || end >= code_len {
                return None;
            }
            if self.part_is_switch_impl(&current) {
                for ip in start..end {
                    let is_ignorable = {
                        let code = self.code.borrow();
                        code.code
                            .get(usize::try_from(ip).unwrap_or(0))
                            .is_some_and(|ins| {
                                is_opcode(ins, avm2_instructions::Kill)
                                    || is_opcode(ins, avm2_instructions::Nop)
                                    || is_opcode(ins, avm2_instructions::Label)
                                    || is_opcode(ins, avm2_instructions::Debug)
                                    || is_opcode(ins, avm2_instructions::DebugLine)
                                    || is_opcode(ins, avm2_instructions::DebugFile)
                            })
                    };
                    if !is_ignorable {
                        return None;
                    }
                }
                return if pushed { Some(current) } else { None };
            }
            if next_parts.len() != 1 {
                return None;
            }
            for ip in start..=end {
                let (is_push_int, is_ignorable) = {
                    let code = self.code.borrow();
                    match code.code.get(usize::try_from(ip).unwrap_or(0)) {
                        Some(ins) => {
                            let op = ins.definition.code;
                            (
                                op == avm2_instructions::PushByte
                                    || op == avm2_instructions::PushShort
                                    || op == avm2_instructions::PushInt,
                                is_opcode(ins, avm2_instructions::Jump)
                                    || is_opcode(ins, avm2_instructions::Nop)
                                    || is_opcode(ins, avm2_instructions::Label)
                                    || is_opcode(ins, avm2_instructions::Debug)
                                    || is_opcode(ins, avm2_instructions::DebugLine)
                                    || is_opcode(ins, avm2_instructions::DebugFile),
                            )
                        }
                        None => (false, false),
                    }
                };
                if is_push_int {
                    if pushed {
                        return None;
                    }
                    pushed = true;
                } else if !is_ignorable {
                    return None;
                }
            }
            current = next_parts[0].clone();
        }
        None
    }

    /// Java `allPathsReachLookupSwitch`: checks a
    /// remaining index-selection expression,
    /// including short-circuit branches, without
    /// following the actual switch bodies or
    /// accepting cycles.
    pub(super) fn all_paths_reach_lookup_switch(
        &self,
        start: &GraphPartRef,
        target: &GraphPartRef,
    ) -> bool {
        let mut states: Vec<(GraphPartRef, i32)> = vec![(target.clone(), 2)];
        let mut pending: Vec<GraphPartRef> = vec![start.clone()];
        while let Some(part) = pending.last().cloned() {
            if state_of(&states, &part) == 2 {
                pending.pop();
                continue;
            }
            if part.borrow().next_parts.is_empty() || self.part_is_switch_impl(&part) {
                return false;
            }
            if let Some(existing) = states
                .iter_mut()
                .find(|(candidate, _)| part_eq(candidate, &part))
            {
                existing.1 = 1;
            } else {
                states.push((part.clone(), 1));
            }
            let mut visit_next = false;
            for next in part.borrow().next_parts.clone() {
                let state = state_of(&states, &next);
                if state == 1 {
                    return false;
                }
                if state == 0 {
                    pending.push(next);
                    visit_next = true;
                    break;
                }
            }
            if !visit_next {
                if let Some(existing) = states
                    .iter_mut()
                    .find(|(candidate, _)| part_eq(candidate, &part))
                {
                    existing.1 = 2;
                }
                pending.pop();
            }
        }
        true
    }
}
