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
use crate::graph::stop_part_kind::StopPartKind;
use crate::graph::throw_state::ThrowState;
use crate::graph::translate_stack::TranslateStack;

impl Graph {
    /// Restores a dialect-cached operand for short-circuit
    /// matching (Java `prepareShortCircuitCondition` hook).
    pub fn prepare_short_circuit_condition(
        &self,
        condition: crate::ir::ExprRef,
        output: &mut Vec<crate::ir::Stmt>,
        stack: &mut TranslateStack,
    ) -> crate::ir::ExprRef {
        match &self.hooks {
            Some(hooks) => hooks.prepare_short_circuit_condition(self, condition, output, stack),
            None => self.base_prepare_short_circuit_condition(condition, output, stack),
        }
    }

    /// Whether the operand stack is shared (Java
    /// `hasSharedOperandStack` hook; base false).
    #[must_use]
    pub fn has_shared_operand_stack(&self) -> bool {
        match &self.hooks {
            Some(hooks) => hooks.has_shared_operand_stack(self),
            None => self.base_has_shared_operand_stack(),
        }
    }

    /// Whether labeled breaks/continues are supported
    /// (Java `supportsLabeledBreaksAndContinues` hook;
    /// base true).
    #[must_use]
    pub fn supports_labeled_breaks_and_continues(&self) -> bool {
        match &self.hooks {
            Some(hooks) => hooks.supports_labeled_breaks_and_continues(self),
            None => self.base_supports_labeled_breaks_and_continues(),
        }
    }

    /// Checks an IP (Java `checkIp` hook; base identity).
    #[must_use]
    pub fn check_ip(&self, ip: i32) -> i32 {
        match &self.hooks {
            Some(hooks) => hooks.check_ip(self, ip),
            None => self.base_check_ip(ip),
        }
    }

    /// Prepares second-pass data (Java `prepareSecondPass`
    /// hook; base copies switch cases/breaks).
    pub fn prepare_second_pass(
        &mut self,
        local_data: &dyn BaseLocalData,
        loops: &[LoopRef],
        throw_states: &[ThrowState],
        list: &[crate::ir::Stmt],
    ) -> Option<crate::graph::second_pass_data::SecondPassData> {
        if let Some(hooks) = self.hooks.clone() {
            return hooks.prepare_second_pass(self, local_data, loops, throw_states, list);
        }
        self.base_prepare_second_pass(local_data, loops, throw_states, list)
    }

    /// Final stack processing (Java `finalProcessStack`
    /// hook; base no-op).
    pub fn final_process_stack(
        &mut self,
        stack: &mut TranslateStack,
        output: &mut Vec<crate::ir::Stmt>,
        path: Option<&str>,
    ) {
        if let Some(hooks) = self.hooks.clone() {
            hooks.final_process_stack(self, stack, output, path);
        } else {
            self.base_final_process_stack(stack, output, path);
        }
    }

    /// Sub-graphs (Java `getSubGraphs` hook; base empty).
    #[must_use]
    pub fn get_sub_graphs(&self) -> Vec<(String, Graph)> {
        match &self.hooks {
            Some(hooks) => hooks.get_sub_graphs(self),
            None => self.base_get_sub_graphs(),
        }
    }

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
        local_data: &Rc<RefCell<dyn BaseLocalData>>,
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
        commands: &[crate::ir::Stmt],
    ) -> Option<crate::ir::ExprRef> {
        match &self.hooks {
            Some(hooks) => hooks.get_short_circuit_right_side(self, commands),
            None => self.base_get_short_circuit_right_side(commands),
        }
    }

    /// Check before decompiling the next section
    /// (Java `check` hook; base null).
    #[allow(
        clippy::too_many_arguments,
        reason = "mirrors the Java check hook signature (PrintCx-bundled)"
    )]
    pub fn check(
        &mut self,
        cx: &mut PrintCx<'_>,
        current_ret: &crate::ir::print_arena::StmtList,
        code: &Rc<dyn GraphSource>,
        stack: &mut TranslateStack,
        parent: Option<&GraphPartRef>,
        part: &GraphPartRef,
        stop_part: &[GraphPartRef],
        stop_part_kind: &[StopPartKind],
        output: &crate::ir::print_arena::StmtList,
        current_loop: Option<&LoopRef>,
    ) -> Option<Vec<crate::ir::Stmt>> {
        if let Some(hooks) = self.hooks.clone() {
            return hooks.check(
                self,
                cx,
                current_ret,
                code,
                stack,
                parent,
                part,
                stop_part,
                stop_part_kind,
                output,
                current_loop,
            );
        }
        self.base_check(
            cx,
            current_ret,
            code,
            stack,
            parent,
            part,
            stop_part,
            stop_part_kind,
            output,
            current_loop,
        )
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
        current_ret: &crate::ir::print_arena::StmtList,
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
        cx: &mut PrintCx<'_>,
        output: &crate::ir::print_arena::StmtList,
        stack: &mut TranslateStack,
        local_data: &Rc<RefCell<dyn BaseLocalData>>,
        prev: Option<&GraphPartRef>,
        part: &GraphPartRef,
        all_parts: &[GraphPartRef],
    ) -> Option<GraphPartRef> {
        match &self.hooks {
            Some(hooks) => hooks
                .check_part_with_output(self, cx, output, stack, local_data, prev, part, all_parts),
            None => self
                .base_check_part_with_output(cx, output, stack, local_data, prev, part, all_parts),
        }
    }

    /// Loop check (Java `checkLoop` port-adapted;
    /// base null).
    pub fn check_loop(
        &self,
        output: &[crate::ir::Stmt],
        part: &GraphPartRef,
        stop_part: &[GraphPartRef],
        loops: &[LoopRef],
        throw_states: &[ThrowState],
    ) -> Option<crate::ir::Stmt> {
        match &self.hooks {
            Some(hooks) => hooks.check_loop(self, output, part, stop_part, loops, throw_states),
            None => self.base_check_loop(output, part, stop_part, loops, throw_states),
        }
    }
}
