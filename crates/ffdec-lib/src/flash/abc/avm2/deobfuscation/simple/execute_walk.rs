// SPDX-License-Identifier: LGPL-3.0-or-later
//! Symbolic-execution walk of
//! `execute_instructions` (split of `execute.rs`
//! for the layout limit).

use std::collections::{HashMap, HashSet};
use std::hash::BuildHasher;
use std::rc::Rc;

use ash_abc_core::structured::{Abc, MethodBody};

use crate::flash::EcmaValue;
use crate::flash::abc::avm2::avm2_code::Avm2Code;
use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::avm2_instructions as op;
use crate::flash::abc::avm2::instructions::if_type_ins::is_if_type;
use crate::flash::abc::avm2::instructions::ins_behavior::behavior_for;
use crate::flash::abc::avm2::local_data_area::LocalDataArea;
use crate::graph::graph_source_item::GraphSourceItem;
use crate::ir::counters::add_path_step;

use super::super::simple_old::{is_get_local, is_set_local, register_id};
use super::execute::{ExecuteInstructionsArgs, is_inline};
use super::{
    EXECUTION_LIMIT, ExecutionResult, deobfuscate_pop_instruction, is_not_compile_time, is_ok_code,
    make_push_ecma,
};

/// Outcome of one execution step.
enum StepOutcome {
    Next,
    Skip,
    Break,
}

/// Outcome of the if-type tail of a step.
enum IfOutcome {
    Ifed,
    Break,
}

/// Mutable state of the symbolic execution.
pub(crate) struct ExecuteWalk<'a, S> {
    static_regs: &'a mut HashMap<i32, EcmaValue, S>,
    code: &'a mut Avm2Code,
    body: &'a mut MethodBody,
    abc: &'a Rc<Abc>,
    local_data: &'a mut LocalDataArea,
    end_idx: i32,
    result: Option<&'a mut ExecutionResult>,
    inline_ins: Option<&'a Avm2Instruction>,
    constants: Avm2ConstantPool,
    refs: HashSet<i64>,
    modified: bool,
    instructions_processed: i32,
    idx: i32,
}

impl<'a, S: BuildHasher> ExecuteWalk<'a, S> {
    /// Seeds walk state from the execute arguments.
    pub(crate) fn new(args: ExecuteInstructionsArgs<'a, 'a, 'a, 'a, 'a, 'a, 'a, S>) -> Self {
        let ExecuteInstructionsArgs {
            static_regs,
            code,
            body,
            abc,
            local_data,
            start_idx,
            end_idx,
            result,
            inline_ins,
        } = args;
        let constants = Avm2ConstantPool::new(abc.clone());
        let refs: HashSet<i64> = code.get_important_offsets(Some(body), false);
        Self {
            static_regs,
            code,
            body,
            abc,
            local_data,
            end_idx,
            result,
            inline_ins,
            constants,
            refs,
            modified: false,
            instructions_processed: 0,
            idx: start_idx,
        }
    }

    /// Drives the execution loop.
    pub(crate) fn run(&mut self) -> bool {
        loop {
            add_path_step();
            if self.idx > self.end_idx {
                break;
            }
            if self.instructions_processed > EXECUTION_LIMIT {
                break;
            }
            let idx_usize = usize::try_from(self.idx).unwrap_or(usize::MAX);
            let Some(current) = self.code.code.get(idx_usize).map(Avm2Instruction::dup) else {
                break;
            };
            if self.instructions_processed > 0 && self.refs.contains(&current.get_address()) {
                break;
            }
            self.modified |= self.code.inline_jump_exit();
            match self.step_main(current) {
                StepOutcome::Next | StepOutcome::Skip => {}
                StepOutcome::Break => break,
            }
        }
        self.modified
    }

    /// Inline setlocal recording + pop replacement.
    fn inline_setlocal(&mut self, ins: &Avm2Instruction, def_code: i32) {
        // Inline setlocal: record the register value
        // and replace with a deobfuscate pop.
        if is_inline(self.inline_ins, ins) && is_set_local(def_code) {
            let reg_id = register_id(ins);
            if let Some(value) = self.local_data.local_registers.get(&reg_id).cloned() {
                self.static_regs.insert(reg_id, value);
            }
            let pop = deobfuscate_pop_instruction(0);
            self.code
                .replace_instruction(self.idx, pop, Some(&mut *self.body));
            self.modified = true;
            // Java keeps the original instruction for the
            // checks/execute below (the setlocal still
            // executes against the data area).
        }
    }

    /// Static getlocal push replacement; `false`
    /// stops the walk.
    fn static_getlocal(
        &mut self,
        ins: &mut Avm2Instruction,
        def_code: &mut i32,
        idx_usize: usize,
    ) -> bool {
        // Static getlocal: replace with a push of the
        // known value (execution below then pushes it).
        if is_get_local(*def_code) {
            let reg_id = register_id(ins);
            if let Some(value) = self.static_regs.get(&reg_id).cloned() {
                let Some(pushins) = make_push_ecma(self.abc, &value) else {
                    return false;
                };
                self.code
                    .replace_instruction(self.idx, pushins, Some(&mut *self.body));
                self.modified = true;
                *ins = self.code.code[idx_usize].dup();
                *def_code = ins.definition.code;
            }
        }
        true
    }

    /// Adjacent `newfunction; pop` removal.
    fn try_remove_new_function(&mut self, def_code: i32) -> bool {
        let idx_usize = usize::try_from(self.idx).unwrap_or(usize::MAX);
        if def_code == op::NewFunction
            && idx_usize + 1 < self.code.code.len()
            && self.code.code[idx_usize + 1].definition.code == op::Pop
        {
            self.code
                .remove_instruction(self.idx + 1, Some(&mut *self.body));
            self.code
                .remove_instruction(self.idx, Some(&mut *self.body));
            self.modified = true;
            return true;
        }
        false
    }

    /// Executes one instruction against the data
    /// area; `false` stops the walk.
    fn execute_behavior(
        &mut self,
        ins: &Avm2Instruction,
        def_code: i32,
        not_compile_supported: bool,
    ) -> bool {
        let behavior = behavior_for(def_code);
        let required = behavior.map_or(0, |b| b.stack_pop_count(ins, Some(self.abc)));
        if i32::try_from(self.local_data.operand_stack.len()).unwrap_or(i32::MAX) < required {
            return false;
        }
        if required > 0 && !not_compile_supported {
            let mut blocked = false;
            for depth in 1..=required {
                let pos = self.local_data.operand_stack.len() - usize::try_from(depth).unwrap_or(0);
                if self
                    .local_data
                    .operand_stack
                    .get(pos)
                    .is_some_and(is_not_compile_time)
                {
                    blocked = true;
                    break;
                }
            }
            if blocked {
                return false;
            }
        }
        let scope_delta = behavior.map_or(0, |b| b.scope_stack_delta(ins, Some(self.abc)));
        if i32::try_from(self.local_data.scope_stack.len()).unwrap_or(i32::MAX) < -scope_delta {
            return false;
        }
        self.local_data.jump = None;
        behavior
            .and_then(|b| b.execute(&mut *self.local_data, &self.constants, ins).ok())
            .unwrap_or(false)
    }

    /// Taken-branch jump rewrite; `false` stops
    /// the walk.
    fn taken_branch(&mut self, ins: &Avm2Instruction, stack_count: i32, target_addr: i64) -> bool {
        // Taken branch: replace with a jump to the
        // target and pop the condition operands.
        // (Java mutates the inserted jump's operand
        // after replaceInstruction; the port computes
        // it beforehand — the jump is 4 bytes and
        // replace keeps the old address.)
        let probe = Avm2Instruction::new_with_code(0, op::Jump, vec![0]);
        let jump_length = i64::from(probe.get_bytes_length());
        let operand = i32::try_from(target_addr - ins.get_address() - jump_length).unwrap_or(0);
        let jump = Avm2Instruction::new_with_code(0, op::Jump, vec![operand]);
        self.code
            .replace_instruction(self.idx, jump, Some(&mut *self.body));
        for _ in 0..stack_count {
            let pop = deobfuscate_pop_instruction(ins.get_address());
            self.code
                .insert_instruction_mapped(self.idx, pop, true, Some(&mut *self.body));
        }
        let jump_pos = self.idx + stack_count;
        let jump_pos_usize = usize::try_from(jump_pos).unwrap_or(usize::MAX);
        let Some(stored_jump) = self.code.code.get(jump_pos_usize).map(Avm2Instruction::dup) else {
            return false;
        };
        match self.code.adr2pos(stored_jump.get_target_address()) {
            Ok(next_idx) => self.idx = next_idx,
            Err(_) => return false,
        }
        true
    }

    /// If-type tail of a step (taken rewrite or
    /// fall-through pops).
    fn handle_if_type(&mut self, ins: &Avm2Instruction, def_code: i32) -> IfOutcome {
        let target_address = ins.get_target_address();
        let Ok(target_idx) = self.code.adr2pos(target_address) else {
            return IfOutcome::Break;
        };
        let target_idx_usize = usize::try_from(target_idx).unwrap_or(usize::MAX);
        let Some(target_ins) = self.code.code.get(target_idx_usize) else {
            return IfOutcome::Break;
        };
        let target_addr = target_ins.get_address();
        let behavior = behavior_for(def_code);
        let stack_delta = behavior.map_or(0, |b| {
            b.stack_push_count(ins, Some(self.abc)) - b.stack_pop_count(ins, Some(self.abc))
        });
        let stack_count = -stack_delta;
        if self.local_data.jump.is_some() {
            if !self.taken_branch(ins, stack_count, target_addr) {
                return IfOutcome::Break;
            }
        } else {
            // Fallen through: replace with deobfuscate
            // pops for the condition operands.
            let pop = deobfuscate_pop_instruction(ins.get_address());
            self.code
                .replace_instruction(self.idx, pop, Some(&mut *self.body));
            for _ in 1..stack_count {
                let pop = deobfuscate_pop_instruction(ins.get_address());
                self.code
                    .insert_instruction_mapped(self.idx, pop, true, Some(&mut *self.body));
            }
            self.idx += 1;
        }
        self.modified = true;
        IfOutcome::Ifed
    }

    /// Writes the execution result when the stack
    /// is fully compile-time.
    fn write_result(&mut self) {
        if let Some(result_ref) = self.result.as_deref_mut()
            && self
                .local_data
                .operand_stack
                .iter()
                .all(|value| !is_not_compile_time(value))
        {
            result_ref.idx = if self.idx == i32::try_from(self.code.code.len()).unwrap_or(i32::MAX)
            {
                self.idx - 1
            } else {
                self.idx
            };
            result_ref.instructions_processed = self.instructions_processed;
            result_ref.stack.clone_from(&self.local_data.operand_stack);
        }
    }

    /// One execution step over `current`.
    fn step_main(&mut self, current: Avm2Instruction) -> StepOutcome {
        let mut ins = current;
        let mut def_code = ins.definition.code;
        self.inline_setlocal(&ins, def_code);
        let idx_usize = usize::try_from(self.idx).unwrap_or(usize::MAX);
        if !self.static_getlocal(&mut ins, &mut def_code, idx_usize) {
            return StepOutcome::Break;
        }
        if self.try_remove_new_function(def_code) {
            return StepOutcome::Skip;
        }
        let behavior = behavior_for(def_code);
        let not_compile_supported = match behavior {
            Some(behavior) => behavior.is_not_compile_time_supported(),
            None => false,
        };
        if !not_compile_supported && !is_ok_code(def_code) {
            return StepOutcome::Break;
        }
        if def_code != op::NewFunction
            && !self.execute_behavior(&ins, def_code, not_compile_supported)
        {
            return StepOutcome::Break;
        }
        let mut ifed = false;
        if is_if_type(def_code) && def_code != op::Jump {
            match self.handle_if_type(&ins, def_code) {
                IfOutcome::Ifed => ifed = true,
                IfOutcome::Break => return StepOutcome::Break,
            }
        } else {
            self.idx += 1;
        }
        self.instructions_processed += 1;
        self.write_result();
        if ifed {
            return StepOutcome::Break;
        }
        if let Some(jump) = self.local_data.jump {
            match self.code.adr2pos(jump) {
                Ok(next_idx) => self.idx = next_idx,
                Err(_) => return StepOutcome::Break,
            }
        }
        StepOutcome::Next
    }
}
