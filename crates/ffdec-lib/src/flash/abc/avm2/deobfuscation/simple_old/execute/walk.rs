// SPDX-License-Identifier: LGPL-3.0-or-later
//! Symbolic-execution walk of
//! `execute_instructions` (split of `mod.rs` for
//! the layout limit).

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use ash_abc_core::structured::{Abc, MethodBody};

use crate::flash::abc::avm2::avm2_code::Avm2Code;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::avm2_instructions as op;
use crate::flash::abc::avm2::instructions::if_type_ins::is_if_type;
use crate::flash::abc::avm2::instructions::ins_behavior::{InsTranslateCtx, behavior_for};
use crate::graph::fast_hasher::{FastHashMap, FastHashSet, fast_hash_map};
use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::item_arena::{ItemId, ids_from_nodes};
use crate::graph::model::local_data::LocalData;
use crate::graph::scope_stack::ScopeStack;
use crate::graph::translate_stack::TranslateStack;
use crate::ir::ExprRef;
use crate::ir::counters::add_path_step;
use crate::ir::node::Node;

use super::super::branch::{BranchOutcome, HandleBranchArgs};
use super::super::replacements::InstructionReplacements;
use super::super::substitution_guard::SubstitutionGuard;
use super::super::{ResettableLocalRegs, required_pops};
use super::args::ExecuteInstructionsArgs;
use super::helpers::pop_instruction;

const EXECUTION_LIMIT: i32 = 30000;

/// Outcome of one execution step.
enum WalkStep {
    Proceed,
    Continue,
    Break,
    Return((bool, i32)),
}

/// Outcome of the second static-getlocal check.
pub(super) enum SecondGet {
    Proceed,
    Break,
    Return,
}

/// Mutable state of the symbolic execution.
pub(crate) struct ExecuteWalk<'a, 'r> {
    pub(super) replacements: &'a mut InstructionReplacements<'r>,
    pub(super) important_offsets: &'a mut Option<HashSet<i64>>,
    pub(super) static_regs: &'a mut FastHashMap<i32, ItemId>,
    pub(super) static_reg_ir: &'a mut HashMap<i32, ExprRef>,
    pub(super) body: &'a mut MethodBody,
    pub(super) abc: &'a Rc<Abc>,
    pub(super) local_data: &'a mut LocalData,
    pub(super) registers: &'a mut ResettableLocalRegs,
    pub(super) code_rc: &'a Rc<Avm2Code>,
    pub(super) inline_ins: &'a [Avm2Instruction],
    pub(super) jump_targets: &'a [i32],
    pub(super) is_static: bool,
    pub(super) output: Vec<ItemId>,
    pub(super) stack: TranslateStack,
    pub(super) local_reg_types: FastHashMap<i32, ItemId>,
    pub(super) local_reg_assignment_ips: FastHashMap<i32, i32>,
    pub(super) scope_stack: ScopeStack,
    pub(super) local_scope_stack: ScopeStack,
    pub(super) max_temp_index: i32,
    pub(super) set_local_pos_to_get_local_pos:
        Rc<std::cell::RefCell<FastHashMap<i32, FastHashSet<i32>>>>,
    pub(super) bottom_set_locals: Rc<std::cell::RefCell<Vec<usize>>>,
    pub(super) guard: SubstitutionGuard,
    pub(super) body_rc: Rc<MethodBody>,
    pub(super) execution_start: i32,
    pub(super) idx: i32,
    pub(super) instructions_processed: i32,
    pub(super) linear_execution: bool,
    pub(super) execution_path: Vec<i32>,
    pub(super) path_invalidated: bool,
    pub(super) min_changed_ip: i32,
}

impl<'a, 'r> ExecuteWalk<'a, 'r> {
    /// Seeds walk state from the execute arguments.
    pub(crate) fn new(
        args: ExecuteInstructionsArgs<'r, 'a, 'a, 'a, 'a, 'a, 'a, 'a, 'a, 'a, 'a, 'a>,
    ) -> Self {
        let ExecuteInstructionsArgs {
            replacements,
            important_offsets,
            static_regs,
            static_reg_ir,
            body,
            abc,
            local_data,
            registers,
            start,
            code_rc,
            inline_ins,
            jump_targets,
            is_static,
            script_index,
            class_index,
        } = args;
        let _ = script_index;
        let _ = class_index;
        //  substitution guard (see
        // `super::super::substitution_guard` module doc).
        let guard = SubstitutionGuard::new(replacements.code_ref(), inline_ins);
        // hoist the per-instruction
        // `Rc::new(body.clone())` (was cloned per
        // translated instruction; Java clients share
        // the live MethodBody object). Refreshed
        // after every in-loop `flush(body)` below so
        // ctx readers never see a staler snapshot
        // than the previous per-instruction clone.
        let body_rc = Rc::new(body.clone());
        let execution_start = i32::try_from(start).unwrap_or(i32::MAX);
        Self {
            replacements,
            important_offsets,
            static_regs,
            static_reg_ir,
            body,
            abc,
            local_data,
            registers,
            code_rc,
            inline_ins,
            jump_targets,
            is_static,
            output: Vec::new(),
            stack: TranslateStack::new(Some(String::new())),
            local_reg_types: fast_hash_map(),
            local_reg_assignment_ips: fast_hash_map(),
            scope_stack: ScopeStack::new(true),
            local_scope_stack: ScopeStack::new(true),
            max_temp_index: 0,
            set_local_pos_to_get_local_pos: Rc::new(std::cell::RefCell::new(fast_hash_map())),
            bottom_set_locals: Rc::new(std::cell::RefCell::new(Vec::new())),
            guard,
            body_rc,
            execution_start,
            idx: execution_start,
            instructions_processed: 0,
            linear_execution: true,
            execution_path: Vec::new(),
            path_invalidated: false,
            min_changed_ip: i32::MAX,
        }
    }

    /// Drives the execution loop.
    pub(crate) fn run(&mut self) -> (bool, i32) {
        loop {
            add_path_step();
            let code_len =
                i32::try_from(self.replacements.code_ref().code.len()).unwrap_or(i32::MAX);
            if self.idx > code_len - 1 || self.idx < 0 {
                break;
            }
            if self.instructions_processed > EXECUTION_LIMIT {
                break;
            }
            let idx_usize = usize::try_from(self.idx).unwrap_or(usize::MAX);
            if self.replacements.has_branch(idx_usize) {
                break;
            }
            self.execution_path.push(self.idx);
            let mut ins = self.replacements.get(idx_usize);
            let def_code = ins.definition.code;
            let is_if_or_switch = is_if_type(def_code) || def_code == op::LookupSwitch;
            if !self.replacements.batch_branches() && is_if_or_switch {
                self.replacements.flush(&mut *self.body);
                self.body_rc = Rc::new(self.body.clone());
                ins = self.replacements.get(idx_usize);
            }
            match self.step_main(&mut ins, def_code, is_if_or_switch) {
                WalkStep::Proceed => {
                    self.instructions_processed += 1;
                }
                WalkStep::Continue => {}
                WalkStep::Break => break,
                WalkStep::Return(value) => return value,
            }
        }
        (false, -1)
    }

    /// Required-pops check + behavior translation;
    /// `false` stops the walk with failure.
    fn translate_ins(&mut self, ins: &Avm2Instruction, def_code: i32) -> bool {
        let required = required_pops(ins, Some(self.abc));
        if i32::try_from(self.stack.size()).unwrap_or(i32::MAX) < required {
            return false;
        }
        {
            let taken = self.stack.take_connected_output().unwrap_or_default();
            let mut combined = ids_from_nodes(taken);
            combined.append(&mut self.output);
            let combined = combined.into_iter().map(Node::from_id).collect();
            self.stack.set_connected_output(0, combined, None);
        }
        {
            let mut ctx = InsTranslateCtx {
                local_data: &mut *self.local_data,
                stack: &mut self.stack,
                ins: Rc::new(ins.dup()),
                output: &mut self.output,
                path: "",
                line_start_instruction: None,
                local_regs: self.registers.map_mut(),
                local_reg_types: &mut self.local_reg_types,
                scope_stack: &mut self.scope_stack,
                local_scope_stack: &mut self.local_scope_stack,
                method_body: Some(self.body_rc.clone()),
                is_static: self.is_static,
                ip: self.idx,
                max_temp_index: &mut self.max_temp_index,
                set_local_pos_to_get_local_pos: self.set_local_pos_to_get_local_pos.clone(),
                bottom_set_locals: self.bottom_set_locals.clone(),
                this_has_default_to_primitive: true,
                local_reg_assignment_ips: &mut self.local_reg_assignment_ips,
                code: Some(self.code_rc.clone()),
            };
            if let Some(behavior) = behavior_for(def_code) {
                behavior.translate(&mut ctx);
            }
        }
        if let Some(restored) = self.stack.take_connected_output() {
            let mut restored = ids_from_nodes(restored);
            restored.append(&mut self.output);
            self.output = restored;
        }
        true
    }

    /// Pop/jump/branch advance tail.
    fn advance(&mut self, ins: &Avm2Instruction, def_code: i32, is_if_or_switch: bool) -> WalkStep {
        let idx_usize = usize::try_from(self.idx).unwrap_or(usize::MAX);
        if def_code == op::Pop {
            if let Some(pop) = pop_instruction(ins.get_address()) {
                self.replacements.put(idx_usize, pop);
            }
            self.min_changed_ip = self.min_changed_ip.min(self.idx);
            self.idx += 1;
            return WalkStep::Proceed;
        }
        if def_code == op::Jump {
            self.linear_execution = false;
            return match self
                .replacements
                .code_ref()
                .adr2pos_nearest(ins.get_target_address(), true)
            {
                Ok(pos) => {
                    self.idx = pos;
                    WalkStep::Proceed
                }
                Err(_) => WalkStep::Return((false, -1)),
            };
        }
        if is_if_or_switch {
            let outcome = super::super::branch::handle_branch(HandleBranchArgs {
                replacements: self.replacements,
                important_offsets: self.important_offsets,
                body: &mut *self.body,
                abc: self.abc,
                stack: &mut self.stack,
                local_data: self.local_data,
                ins,
                idx: self.idx,
                execution_start: self.execution_start,
                linear_execution: self.linear_execution,
                path_invalidated: self.path_invalidated,
                execution_path: &self.execution_path,
            });
            return match outcome {
                BranchOutcome::FoldedReturn => WalkStep::Return((false, -1)),
                BranchOutcome::EagerChanged(new_min) => {
                    self.min_changed_ip = self.min_changed_ip.min(new_min);
                    WalkStep::Return((true, self.min_changed_ip))
                }
            };
        }
        self.idx += 1;
        WalkStep::Proceed
    }

    /// One execution step over `ins`.
    fn step_main(
        &mut self,
        ins: &mut Avm2Instruction,
        def_code: i32,
        is_if_or_switch: bool,
    ) -> WalkStep {
        self.dup_top(def_code);
        if self.pop_new_function(ins, def_code) {
            return WalkStep::Continue;
        }
        if !self.translate_ins(ins, def_code) {
            return WalkStep::Return((false, -1));
        }
        self.inline_substitute(ins, def_code);
        if !self.static_getlocal_first(ins, def_code) {
            return WalkStep::Return((false, -1));
        }
        let def_code = ins.definition.code;
        if !self.ok_check(def_code) {
            return WalkStep::Break;
        }
        match self.static_getlocal_second(ins, def_code) {
            SecondGet::Proceed => {}
            SecondGet::Break => return WalkStep::Break,
            SecondGet::Return => return WalkStep::Return((false, -1)),
        }
        self.advance(ins, def_code, is_if_or_switch)
    }
}
