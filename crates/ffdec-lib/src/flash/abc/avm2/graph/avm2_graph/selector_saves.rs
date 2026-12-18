// SPDX-License-Identifier: LGPL-3.0-or-later
//! Finally-selector save removal split of
//! `AVM2Graph` (Java `removeFinallySelectorSaves` /
//! `isFinallySelectorRestore`).

use crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
use crate::flash::abc::avm2_local_data::Avm2LocalData;
use crate::graph::block::{block_subs_mut, block_subs_ref};
use crate::graph::graph::Graph;
use crate::graph::graph::cmd_list::CmdList;
use crate::graph::graph::print_state::PrintCx;
use crate::graph::graph_part::{GraphPartRef, part_eq};
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::pop_item::PopItem;
use crate::graph::stop_part_kind::StopPartKind;
use crate::graph::translate_stack::TranslateStack;

use super::Avm2Graph;
use super::finally_switch_helpers::{find_finally_selector_switch, stack_pos};

/// Removes saves of the hidden finally selector
/// around nested try blocks (Java
/// `removeFinallySelectorSaves`).
#[allow(
    clippy::expect_used,
    reason = "block subs were just checked with is_block_item in the same branch"
)]
pub(super) fn remove_finally_selector_saves(
    owner: &Avm2Graph,
    graph: &Graph,
    commands: &mut Vec<Box<dyn GraphTargetItem>>,
    local_data: &Avm2LocalData,
    switch_part: &GraphPartRef,
    all_parts: &[GraphPartRef],
) {
    let mut i = 0usize;
    while i < commands.len() {
        let mut remove_current = false;
        if crate::graph::block::is_block_item(commands[i].as_ref()) {
            let subs_len = block_subs_ref(commands[i].as_ref()).map_or(0, |subs| subs.len());
            for sub_index in 0..subs_len {
                let mut subs = block_subs_mut(&mut commands[i]).expect("block subs");
                remove_finally_selector_saves(
                    owner,
                    graph,
                    subs[sub_index],
                    local_data,
                    switch_part,
                    all_parts,
                );
            }
        } else if let Some(set_local) = commands[i].as_any().downcast_ref::<SetLocalAvm2Item>()
            && commands[i].base().src.is_some()
            && let Some(value) = set_local.get_value()
        {
            let uncoerced = value.get_not_coerced();
            if let Some(pop) = uncoerced.as_any().downcast_ref::<PopItem>()
                && pop.resolved_value.is_none()
            {
                let save_ip = {
                    let code = owner.code.borrow();
                    let address = commands[i]
                        .base()
                        .src
                        .as_ref()
                        .map_or(0, |src| src.get_address());
                    code.adr2pos(address).unwrap_or(-1)
                };
                let usages = local_data.get_set_local_usages(save_ip);
                if usages.len() == 1
                    && stack_pos(local_data, usize::try_from(save_ip).unwrap_or(0))
                        == stack_pos(
                            local_data,
                            usize::try_from(switch_part.borrow().end).unwrap_or(0),
                        )
                    && is_finally_selector_restore(
                        owner,
                        graph,
                        usages.iter().next().copied().unwrap_or(-1),
                        set_local.reg_index,
                        switch_part,
                        all_parts,
                    )
                {
                    remove_current = true;
                }
            }
        }
        if remove_current {
            commands.remove(i);
        } else {
            i += 1;
        }
    }
}

/// Whether a saved local is read only to feed the
/// known finally dispatch (Java
/// `isFinallySelectorRestore`).
fn is_finally_selector_restore(
    owner: &Avm2Graph,
    graph: &Graph,
    read_ip: i32,
    register: i32,
    switch_part: &GraphPartRef,
    all_parts: &[GraphPartRef],
) -> bool {
    let code = owner.code.borrow();
    find_finally_selector_switch(graph, &code.code, read_ip, register, all_parts)
        .is_some_and(|found| part_eq(&found, switch_part))
}

impl Avm2Graph {
    /// Java `checkPartOutput` hook body (detect, then
    /// catch printing).
    #[allow(
        clippy::too_many_arguments,
        reason = "Java checkPartOutput arity forwarded to the checkTry halves"
    )]
    pub(super) fn check_part_output_hook(
        &self,
        graph: &mut Graph,
        cx: &mut PrintCx<'_>,
        current_ret: &CmdList,
        stack: &mut TranslateStack,
        part: &GraphPartRef,
        stop_part: &[GraphPartRef],
        stop_part_kind: &[StopPartKind],
        recursion_level: i32,
    ) -> bool {
        let Some(detection) = self.check_try_detect(
            graph,
            cx,
            current_ret,
            stack,
            part,
            stop_part,
            stop_part_kind,
            recursion_level,
        ) else {
            return false;
        };
        self.check_try_catch(
            graph,
            cx,
            current_ret,
            stack,
            stop_part,
            stop_part_kind,
            recursion_level,
            detection,
        )
    }
}
