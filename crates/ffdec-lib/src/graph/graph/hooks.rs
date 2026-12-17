// SPDX-License-Identifier: LGPL-3.0-or-later
//! Hook dispatchers of the `Graph` loop walk (split
//! of `Graph.java`): when subclass hooks are
//! installed (`Graph::new_with_hooks`), calls route
//! to them (Java virtual dispatch); otherwise the
//! `base_*` bodies run. The big `check`-family
//! dispatchers live in `hooks_dispatch`.

use std::rc::Rc;

use crate::flash::base_local_data::BaseLocalData;
use crate::flash::final_process_local_data::FinalProcessLocalData;
use crate::graph::graph::Graph;
use crate::graph::graph::cmd_list::CmdList;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::loop_::LoopRef;
use crate::graph::model::switch_item::SwitchItem;
use crate::graph::model::ternar_op_item::TernarOpItem;
use crate::graph::throw_state::ThrowState;
use crate::graph::translate_stack::TranslateStack;

impl Graph {
    /// Whether a part can be a break candidate (Java
    /// `canBeBreakCandidate` hook; base true).
    pub fn can_be_break_candidate(
        &self,
        local_data: &dyn BaseLocalData,
        part: &GraphPartRef,
        throw_states: &[ThrowState],
    ) -> bool {
        match &self.hooks {
            Some(hooks) => hooks.can_be_break_candidate(self, local_data, part, throw_states),
            None => self.base_can_be_break_candidate(local_data, part, throw_states),
        }
    }

    /// Base `canBeBreakCandidate` (Java base body).
    pub fn base_can_be_break_candidate(
        &self,
        _local_data: &dyn BaseLocalData,
        _part: &GraphPartRef,
        _throw_states: &[ThrowState],
    ) -> bool {
        true
    }

    /// Hook run for each walked part (Java `checkGetLoopsPart`;
    /// base no-op).
    pub fn check_get_loops_part(&self, _part: &GraphPartRef) {}

    /// Whether a part is a switch (Java `partIsSwitch` hook;
    /// base false).
    #[must_use]
    pub fn part_is_switch(&self, part: &GraphPartRef) -> bool {
        match &self.hooks {
            Some(hooks) => hooks.part_is_switch(self, part),
            None => self.base_part_is_switch(part),
        }
    }

    /// Base `partIsSwitch` (Java base body).
    #[must_use]
    pub fn base_part_is_switch(&self, _part: &GraphPartRef) -> bool {
        false
    }

    /// Whether pops can be resolved after exit ifs
    /// (Java `canResolvePopsAfterExitIfs` hook; base
    /// false).
    #[must_use]
    pub fn can_resolve_pops_after_exit_ifs(&self) -> bool {
        match &self.hooks {
            Some(hooks) => hooks.can_resolve_pops_after_exit_ifs(self),
            None => self.base_can_resolve_pops_after_exit_ifs(),
        }
    }

    /// Whether a part can be empty (Java
    /// `isPartEmpty` hook; base false).
    pub fn is_part_empty(&self, part: &GraphPartRef) -> bool {
        match &self.hooks {
            Some(hooks) => hooks.is_part_empty(self, part),
            None => self.base_is_part_empty(part),
        }
    }

    /// Hook run before the loop walk (Java
    /// `beforeGetLoops`; base no-op).
    pub fn before_get_loops(
        &mut self,
        local_data: &Rc<std::cell::RefCell<dyn BaseLocalData>>,
        path: Option<&str>,
        all_parts: &[GraphPartRef],
        throw_states: &mut [ThrowState],
    ) {
        if let Some(hooks) = self.hooks.clone() {
            hooks.before_get_loops(self, local_data, path, all_parts, throw_states);
        } else {
            self.base_before_get_loops(&*local_data.borrow(), path, all_parts, throw_states);
        }
    }

    /// Hook run after the loop walk (Java
    /// `afterGetLoops`; base no-op).
    pub fn after_get_loops(
        &self,
        local_data: &Rc<std::cell::RefCell<dyn BaseLocalData>>,
        path: Option<&str>,
        all_parts: &[GraphPartRef],
    ) {
        match &self.hooks {
            Some(hooks) => hooks.after_get_loops(self, local_data, path, all_parts),
            None => self.base_after_get_loops(&*local_data.borrow(), path, all_parts),
        }
    }

    /// Whether a visited part can be handled (Java
    /// `canHandleVisited` hook; base true).
    pub fn can_handle_visited(&self, local_data: &dyn BaseLocalData, part: &GraphPartRef) -> bool {
        match &self.hooks {
            Some(hooks) => hooks.can_handle_visited(self, local_data, part),
            None => self.base_can_handle_visited(local_data, part),
        }
    }

    /// Whether a part is return-only (Java
    /// `isPartReturnOnly` hook; base false).
    pub fn is_part_return_only(&self, part: &GraphPartRef) -> bool {
        match &self.hooks {
            Some(hooks) => hooks.is_part_return_only(self, part),
            None => self.base_is_part_return_only(part),
        }
    }

    /// Whether a loop can use a precontinue (Java
    /// `canUsePrecontinue` hook; base true).
    pub fn can_use_precontinue(&self, local_data: &dyn BaseLocalData, loop_: &LoopRef) -> bool {
        match &self.hooks {
            Some(hooks) => hooks.can_use_precontinue(self, local_data, loop_),
            None => self.base_can_use_precontinue(local_data, loop_),
        }
    }

    /// Whether a loop can be handled (Java
    /// `canHandleLoop` hook; base true).
    pub fn can_handle_loop(
        &self,
        local_data: &dyn BaseLocalData,
        part: &GraphPartRef,
        loops: &[LoopRef],
        throw_states: &[ThrowState],
    ) -> bool {
        match &self.hooks {
            Some(hooks) => hooks.can_handle_loop(self, local_data, part, loops, throw_states),
            None => self.base_can_handle_loop(local_data, part, loops, throw_states),
        }
    }

    /// Processes other items (Java `processOther`
    /// hook; base no-op).
    pub fn process_other(&mut self, list: &mut Vec<Box<dyn GraphTargetItem>>, last_loop_id: i64) {
        if let Some(hooks) = self.hooks.clone() {
            hooks.process_other(self, list, last_loop_id);
        } else {
            self.base_process_other(list, last_loop_id);
        }
    }

    /// Final-process data (Java `getFinalData` hook).
    pub fn get_final_data(
        &self,
        local_data: &dyn BaseLocalData,
        loops: Vec<LoopRef>,
        throw_states: &[ThrowState],
    ) -> FinalProcessLocalData {
        match &self.hooks {
            Some(hooks) => hooks.get_final_data(self, local_data, loops, throw_states),
            None => self.base_get_final_data(local_data, loops, throw_states),
        }
    }

    /// Throw states for the graph (Java
    /// `getThrowStates`; base empty).
    pub fn get_throw_states(
        &mut self,
        local_data: &Rc<std::cell::RefCell<dyn BaseLocalData>>,
        all_parts: &[GraphPartRef],
    ) -> Vec<ThrowState> {
        if let Some(hooks) = self.hooks.clone() {
            hooks.get_throw_states(self, local_data, all_parts)
        } else {
            self.base_get_throw_states(&*local_data.borrow(), all_parts)
        }
    }

    /// Independent switch-case tail (Java
    /// `getIndependentSwitchCaseTail` hook; base
    /// null).
    pub fn get_independent_switch_case_tail(
        &self,
        cases: &[GraphPartRef],
        loops: &[LoopRef],
        throw_states: &[ThrowState],
    ) -> Option<GraphPartRef> {
        match &self.hooks {
            Some(hooks) => hooks.get_independent_switch_case_tail(self, cases, loops, throw_states),
            None => self.base_get_independent_switch_case_tail(cases, loops, throw_states),
        }
    }

    /// Printed children of an item (Java
    /// `getPrintedChildren`; base delegates to the
    /// item's printed children).
    pub fn get_printed_children(
        &self,
        item: &dyn GraphTargetItem,
    ) -> Option<Vec<Box<dyn GraphTargetItem>>> {
        match &self.hooks {
            Some(hooks) => hooks.get_printed_children(self, item),
            None => self.base_get_printed_children(item),
        }
    }

    /// Checks a switch (Java `checkSwitch` hook;
    /// base no-op).
    pub fn check_switch(
        &self,
        local_data: &dyn BaseLocalData,
        switch_item: &mut SwitchItem,
        other_sides: &[Box<dyn GraphTargetItem>],
        output: &CmdList,
    ) {
        match &self.hooks {
            Some(hooks) => {
                hooks.check_switch(self, local_data, switch_item, other_sides, output);
            }
            None => self.base_check_switch(local_data, switch_item, other_sides, output),
        }
    }

    /// If expression (Java `getIfExpression` hook;
    /// base pops).
    pub fn get_if_expression(
        &self,
        local_data: &dyn BaseLocalData,
        stack: &mut TranslateStack,
        output: &mut Vec<Box<dyn GraphTargetItem>>,
    ) -> Option<Box<dyn GraphTargetItem>> {
        match &self.hooks {
            Some(hooks) => hooks.get_if_expression(self, local_data, stack, output),
            None => self.base_get_if_expression(local_data, stack, output),
        }
    }

    /// Handles a ternar (Java `handleTernar` hook).
    #[must_use]
    pub fn handle_ternar(&self, ternar: TernarOpItem) -> Box<dyn GraphTargetItem> {
        match &self.hooks {
            Some(hooks) => hooks.handle_ternar(self, ternar),
            None => self.base_handle_ternar(ternar),
        }
    }

    /// Moves all commands (Java `makeAllCommands`
    /// hook).
    pub fn make_all_commands(
        &self,
        commands: &mut Vec<Box<dyn GraphTargetItem>>,
        stack: &mut TranslateStack,
    ) {
        match &self.hooks {
            Some(hooks) => hooks.make_all_commands(self, commands, stack),
            None => self.base_make_all_commands(commands, stack),
        }
    }

    /// Moves branch commands (Java
    /// `makeAllBranchCommands` hook; base =
    /// `makeAllCommands`).
    pub fn make_all_branch_commands_cmd(
        &self,
        list: &CmdList,
        stack: &mut TranslateStack,
        branches_leave_values: bool,
    ) {
        match &self.hooks {
            Some(hooks) => {
                hooks.make_all_branch_commands_cmd(self, list, stack, branches_leave_values);
            }
            None => {
                self.base_make_all_branch_commands_cmd(list, stack, branches_leave_values);
            }
        }
    }

    /// Final process after (Java `finalProcessAfter`
    /// hook).
    pub fn final_process_after(
        &mut self,
        list: &mut Vec<Box<dyn GraphTargetItem>>,
        level: i32,
        local_data: &mut FinalProcessLocalData,
        path: Option<&str>,
    ) {
        if let Some(hooks) = self.hooks.clone() {
            hooks.final_process_after(self, list, level, local_data, path);
        } else {
            self.base_final_process_after(list, level, local_data, path);
        }
    }

    /// Final process (Java `finalProcess` hook).
    pub fn final_process(
        &mut self,
        parent: Option<&dyn GraphTargetItem>,
        list: &mut Vec<Box<dyn GraphTargetItem>>,
        level: i32,
        local_data: &mut FinalProcessLocalData,
        path: Option<&str>,
    ) {
        if let Some(hooks) = self.hooks.clone() {
            hooks.final_process(self, parent, list, level, local_data, path);
        } else {
            self.base_final_process(parent, list, level, local_data, path);
        }
    }

    pub(crate) fn clear_loops(loops: &[LoopRef]) {
        for loop_ref in loops {
            loop_ref.borrow_mut().phase = 0;
        }
    }

    pub(crate) fn clear_throw_states(throw_states: &mut [ThrowState]) {
        for ts in throw_states.iter_mut() {
            ts.state = 0;
        }
    }
}
