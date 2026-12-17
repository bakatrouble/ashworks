// SPDX-License-Identifier: LGPL-3.0-or-later
//! `check`-family hook dispatchers of `Graph`
//! (split of `hooks.rs`): subclass hooks first,
//! `base_*` bodies otherwise.

use std::any::Any;
use std::cell::RefCell;
use std::rc::Rc;

use crate::flash::base_local_data::BaseLocalData;
use crate::graph::graph::Graph;
use crate::graph::graph::cmd_list::CmdList;
use crate::graph::graph::print_state::PrintCx;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_source::GraphSource;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::loop_::LoopRef;
use crate::graph::model::goto_item::GotoItem;
use crate::graph::stop_part_kind::StopPartKind;
use crate::graph::throw_state::ThrowState;
use crate::graph::translate_stack::TranslateStack;
use crate::helpers::reference::Reference;

impl Graph {
    /// Checks a part, possibly substituting another
    /// (Java `checkPart` hook; base returns the part
    /// unchanged).
    pub fn check_part(
        &self,
        local_data: &dyn BaseLocalData,
        prev: Option<&GraphPartRef>,
        part: &GraphPartRef,
    ) -> Option<GraphPartRef> {
        match &self.hooks {
            Some(hooks) => hooks.check_part(self, local_data, prev, part),
            None => self.base_check_part(local_data, prev, part),
        }
    }

    /// Checks the built graph (Java `checkGraph`
    /// hook; base no-op).
    pub fn check_graph(&self, all_blocks: &[GraphPartRef]) {
        match &self.hooks {
            Some(hooks) => hooks.check_graph(self, all_blocks),
            None => self.base_check_graph(all_blocks),
        }
    }

    /// Next parts of a part (Java `getNextParts`;
    /// base returns `part.nextParts`).
    #[must_use]
    pub fn get_next_parts(
        &self,
        local_data: &dyn BaseLocalData,
        part: &GraphPartRef,
    ) -> Vec<GraphPartRef> {
        match &self.hooks {
            Some(hooks) => hooks.get_next_parts(self, local_data, part),
            None => self.base_get_next_parts(local_data, part),
        }
    }

    /// Prepares local data for a branch (Java
    /// `prepareBranchLocalData` hook; base identity).
    pub fn prepare_branch_local_data(
        &self,
        local_data: &Rc<RefCell<dyn BaseLocalData>>,
    ) -> Rc<RefCell<dyn BaseLocalData>> {
        match &self.hooks {
            Some(hooks) => hooks.prepare_branch_local_data(self, local_data),
            None => self.base_prepare_branch_local_data(local_data),
        }
    }

    /// Backs up walked local data (Java
    /// `backupWalkedLocalData` hook; base none).
    #[must_use]
    pub fn backup_walked_local_data(&self, local_data: &dyn BaseLocalData) -> Option<Box<dyn Any>> {
        match &self.hooks {
            Some(hooks) => hooks.backup_walked_local_data(self, local_data),
            None => self.base_backup_walked_local_data(local_data),
        }
    }

    /// Restores backed-up local data (Java
    /// `restoreWalkedLocalData` hook; base no-op).
    pub fn restore_walked_local_data(
        &self,
        local_data: &dyn BaseLocalData,
        backup: Option<Box<dyn Any>>,
    ) {
        match &self.hooks {
            Some(hooks) => hooks.restore_walked_local_data(self, local_data, backup),
            None => self.base_restore_walked_local_data(local_data, backup),
        }
    }

    /// Right side of a short-circuit condition (Java
    /// `getShortCircuitRightSide` hook; base pops).
    #[must_use]
    pub fn get_short_circuit_right_side(
        &self,
        commands: &[Box<dyn GraphTargetItem>],
    ) -> Option<Box<dyn GraphTargetItem>> {
        match &self.hooks {
            Some(hooks) => hooks.get_short_circuit_right_side(self, commands),
            None => self.base_get_short_circuit_right_side(commands),
        }
    }

    /// Check before decompiling the next section
    /// (Java `check` hook; base null).
    #[allow(
        clippy::too_many_arguments,
        reason = "mirrors the 21-argument Java check hook"
    )]
    pub fn check(
        &self,
        has_empty_stack_pops: &Reference<bool>,
        current_ret: &CmdList,
        found_gotos: &mut Vec<GotoItem>,
        part_codes: &mut Vec<(GraphPartRef, CmdList)>,
        part_code_pos: &mut Vec<(GraphPartRef, i32)>,
        visited: &mut Vec<GraphPartRef>,
        code: &Rc<dyn GraphSource>,
        local_data: &Rc<RefCell<dyn BaseLocalData>>,
        all_parts: &[GraphPartRef],
        stack: &mut TranslateStack,
        parent: Option<&GraphPartRef>,
        part: &GraphPartRef,
        stop_part: &[GraphPartRef],
        stop_part_kind: &[StopPartKind],
        loops: &[LoopRef],
        throw_states: &[ThrowState],
        output: &CmdList,
        current_loop: Option<&LoopRef>,
        static_operation: i32,
        path: Option<&str>,
    ) -> Option<Vec<Box<dyn GraphTargetItem>>> {
        match &self.hooks {
            Some(hooks) => hooks.check(
                self,
                has_empty_stack_pops,
                current_ret,
                found_gotos,
                part_codes,
                part_code_pos,
                visited,
                code,
                local_data,
                all_parts,
                stack,
                parent,
                part,
                stop_part,
                stop_part_kind,
                loops,
                throw_states,
                output,
                current_loop,
                static_operation,
                path,
            ),
            None => self.base_check(
                has_empty_stack_pops,
                current_ret,
                found_gotos,
                part_codes,
                part_code_pos,
                visited,
                code,
                local_data,
                all_parts,
                stack,
                parent,
                part,
                stop_part,
                stop_part_kind,
                loops,
                throw_states,
                output,
                current_loop,
                static_operation,
                path,
            ),
        }
    }

    /// Check before processing with output (Java
    /// `checkPartOutput` hook; base false).
    #[allow(
        clippy::too_many_arguments,
        reason = "mirrors the 21-argument Java checkPartOutput hook"
    )]
    pub fn check_part_output(
        &mut self,
        cx: &mut PrintCx<'_>,
        current_ret: &CmdList,
        stack: &mut TranslateStack,
        parent: Option<&GraphPartRef>,
        part: &GraphPartRef,
        stop_part: &[GraphPartRef],
        stop_part_kind: &[StopPartKind],
        current_loop: Option<&LoopRef>,
        recursion_level: i32,
    ) -> bool {
        if let Some(hooks) = self.hooks.clone() {
            hooks.check_part_output(
                self,
                cx,
                current_ret,
                stack,
                parent,
                part,
                stop_part,
                stop_part_kind,
                current_loop,
                recursion_level,
            )
        } else {
            self.base_check_part_output(
                cx,
                current_ret,
                stack,
                parent,
                part,
                stop_part,
                stop_part_kind,
                current_loop,
                recursion_level,
            )
        }
    }

    /// Check of part with output (Java
    /// `checkPartWithOutput`; base delegates to
    /// `checkPart`).
    pub fn check_part_with_output(
        &self,
        output: &CmdList,
        stack: &mut TranslateStack,
        local_data: &Rc<RefCell<dyn BaseLocalData>>,
        prev: Option<&GraphPartRef>,
        part: &GraphPartRef,
        all_parts: &[GraphPartRef],
    ) -> Option<GraphPartRef> {
        match &self.hooks {
            Some(hooks) => {
                hooks.check_part_with_output(self, output, stack, local_data, prev, part, all_parts)
            }
            None => {
                self.base_check_part_with_output(output, stack, local_data, prev, part, all_parts)
            }
        }
    }

    /// Loop check (Java `checkLoop` port-adapted;
    /// base null).
    pub fn check_loop(
        &self,
        output: &[Box<dyn GraphTargetItem>],
        part: &GraphPartRef,
        stop_part: &[GraphPartRef],
        loops: &[LoopRef],
        throw_states: &[ThrowState],
    ) -> Option<Box<dyn GraphTargetItem>> {
        match &self.hooks {
            Some(hooks) => hooks.check_loop(self, output, part, stop_part, loops, throw_states),
            None => self.base_check_loop(output, part, stop_part, loops, throw_states),
        }
    }
}
