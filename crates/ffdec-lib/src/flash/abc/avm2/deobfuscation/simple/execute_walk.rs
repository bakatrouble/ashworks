// SPDX-License-Identifier: LGPL-3.0-or-later
//! Symbolic-execution phases of
//! `execute_instructions` (split of `execute.rs`
//! for the layout limit): the code under edit, the
//! caller's register state, and the executor's own
//! state are separate values passed to the free
//! phase functions below.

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
use crate::ir::counters::increment_path_counter;

use super::super::simple_walk::{is_get_local, is_set_local, register_id};
use super::execute::{IfOutcome, handle_if_type, is_inline};
use super::{
    EXECUTION_LIMIT, ExecutionResult, deobfuscate_pop_instruction, is_not_compile_time, is_ok_code,
    make_push_ecma,
};

/// The instruction stream being rewritten, with
/// the method body its edits must stay mapped to.
pub struct CodeUnderEdit<'a> {
    pub(crate) code: &'a mut Avm2Code,
    pub(crate) body: &'a mut MethodBody,
}

/// Caller-owned register tracking driven by the
/// executor.
pub struct RegisterState<'a, S> {
    pub(crate) static_regs: &'a mut HashMap<i32, EcmaValue, S>,
    pub(crate) local_data: &'a mut LocalDataArea,
}

/// Executor-owned state: caches plus the cursor.
pub(crate) struct ExecutionState {
    pub(crate) constants: Avm2ConstantPool,
    pub(crate) refs: HashSet<i64>,
    pub(crate) modified: bool,
    pub(crate) instructions_processed: i32,
    pub(crate) idx: i32,
    pub(crate) end_idx: i32,
}

/// Outcome of one execution step.
enum StepOutcome {
    Next,
    Skip,
    Break,
}

/// Drives the execution loop.
pub(crate) fn run_execution<S: BuildHasher>(
    code: &mut CodeUnderEdit<'_>,
    registers: &mut RegisterState<'_, S>,
    abc: &Rc<Abc>,
    inline_ins: Option<&Avm2Instruction>,
    result: &mut Option<&mut ExecutionResult>,
    state: &mut ExecutionState,
) -> bool {
    loop {
        increment_path_counter();
        if state.idx > state.end_idx {
            break;
        }
        if state.instructions_processed > EXECUTION_LIMIT {
            break;
        }
        let idx_usize = usize::try_from(state.idx).unwrap_or(usize::MAX);
        let Some(current) = code.code.code.get(idx_usize).map(Avm2Instruction::dup) else {
            break;
        };
        if state.instructions_processed > 0 && state.refs.contains(&current.get_address()) {
            break;
        }
        state.modified |= code.code.inline_jump_exit();
        match execute_one_instruction(code, registers, abc, inline_ins, result, state, current) {
            StepOutcome::Next | StepOutcome::Skip => {}
            StepOutcome::Break => break,
        }
    }
    state.modified
}

/// Inline setlocal recording + pop replacement.
fn inline_setlocal<S: BuildHasher>(
    code: &mut CodeUnderEdit<'_>,
    registers: &mut RegisterState<'_, S>,
    modified: &mut bool,
    inline_ins: Option<&Avm2Instruction>,
    ins: &Avm2Instruction,
    def_code: i32,
    idx: i32,
) {
    // Inline setlocal: record the register value
    // and replace with a deobfuscate pop.
    if is_inline(inline_ins, ins) && is_set_local(def_code) {
        let reg_id = register_id(ins);
        if let Some(value) = registers.local_data.local_registers.get(&reg_id).cloned() {
            registers.static_regs.insert(reg_id, value);
        }
        let pop = deobfuscate_pop_instruction(0);
        code.code
            .replace_instruction(idx, pop, Some(&mut *code.body));
        *modified = true;
        // Java keeps the original instruction for the
        // checks/execute below (the setlocal still
        // executes against the data area).
    }
}

/// Static getlocal push replacement; `false`
/// stops the walk.
fn static_getlocal<S: BuildHasher>(
    abc: &Rc<Abc>,
    code: &mut CodeUnderEdit<'_>,
    registers: &mut RegisterState<'_, S>,
    modified: &mut bool,
    ins: &mut Avm2Instruction,
    def_code: &mut i32,
    idx: i32,
) -> bool {
    // Static getlocal: replace with a push of the
    // known value (execution below then pushes it).
    if is_get_local(*def_code) {
        let reg_id = register_id(ins);
        if let Some(value) = registers.static_regs.get(&reg_id).cloned() {
            let Some(pushins) = make_push_ecma(abc, &value) else {
                return false;
            };
            code.code
                .replace_instruction(idx, pushins, Some(&mut *code.body));
            *modified = true;
            let idx_usize = usize::try_from(idx).unwrap_or(usize::MAX);
            *ins = code.code.code[idx_usize].dup();
            *def_code = ins.definition.code;
        }
    }
    true
}

/// Adjacent `newfunction; pop` removal.
fn remove_new_function_pop(
    code: &mut CodeUnderEdit<'_>,
    modified: &mut bool,
    def_code: i32,
    idx: i32,
) -> bool {
    let idx_usize = usize::try_from(idx).unwrap_or(usize::MAX);
    if def_code == op::NewFunction
        && idx_usize + 1 < code.code.code.len()
        && code.code.code[idx_usize + 1].definition.code == op::Pop
    {
        code.code.remove_instruction(idx + 1, Some(&mut *code.body));
        code.code.remove_instruction(idx, Some(&mut *code.body));
        *modified = true;
        return true;
    }
    false
}

/// Executes one instruction against the data
/// area; `false` stops the walk.
fn execute_behavior(
    local_data: &mut LocalDataArea,
    constants: &Avm2ConstantPool,
    abc: &Rc<Abc>,
    ins: &Avm2Instruction,
    def_code: i32,
    not_compile_supported: bool,
) -> bool {
    let behavior = behavior_for(def_code);
    let required = behavior.map_or(0, |b| b.stack_pop_count(ins, Some(abc)));
    if i32::try_from(local_data.operand_stack.len()).unwrap_or(i32::MAX) < required {
        return false;
    }
    if required > 0 && !not_compile_supported {
        let mut blocked = false;
        for depth in 1..=required {
            let pos = local_data.operand_stack.len() - usize::try_from(depth).unwrap_or(0);
            if local_data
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
    let scope_delta = behavior.map_or(0, |b| b.scope_stack_delta(ins, Some(abc)));
    if i32::try_from(local_data.scope_stack.len()).unwrap_or(i32::MAX) < -scope_delta {
        return false;
    }
    local_data.jump = None;
    behavior
        .and_then(|b| b.execute(local_data, constants, ins).ok())
        .unwrap_or(false)
}

/// Writes the execution result when the stack
/// is fully compile-time.
fn capture_result(
    result: &mut Option<&mut ExecutionResult>,
    local_data: &LocalDataArea,
    code_len: usize,
    idx: i32,
    instructions_processed: i32,
) {
    if let Some(result_ref) = result.as_deref_mut()
        && local_data
            .operand_stack
            .iter()
            .all(|value| !is_not_compile_time(value))
    {
        result_ref.idx = if idx == i32::try_from(code_len).unwrap_or(i32::MAX) {
            idx - 1
        } else {
            idx
        };
        result_ref.instructions_processed = instructions_processed;
        result_ref.stack.clone_from(&local_data.operand_stack);
    }
}

/// One execution step over `current`.
fn execute_one_instruction<S: BuildHasher>(
    code: &mut CodeUnderEdit<'_>,
    registers: &mut RegisterState<'_, S>,
    abc: &Rc<Abc>,
    inline_ins: Option<&Avm2Instruction>,
    result: &mut Option<&mut ExecutionResult>,
    state: &mut ExecutionState,
    current: Avm2Instruction,
) -> StepOutcome {
    let mut ins = current;
    let mut def_code = ins.definition.code;
    inline_setlocal(
        code,
        registers,
        &mut state.modified,
        inline_ins,
        &ins,
        def_code,
        state.idx,
    );
    if !static_getlocal(
        abc,
        code,
        registers,
        &mut state.modified,
        &mut ins,
        &mut def_code,
        state.idx,
    ) {
        return StepOutcome::Break;
    }
    if remove_new_function_pop(code, &mut state.modified, def_code, state.idx) {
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
        && !execute_behavior(
            registers.local_data,
            &state.constants,
            abc,
            &ins,
            def_code,
            not_compile_supported,
        )
    {
        return StepOutcome::Break;
    }
    let mut ifed = false;
    if is_if_type(def_code) && def_code != op::Jump {
        match handle_if_type(
            abc,
            code,
            registers.local_data,
            &mut state.idx,
            &ins,
            def_code,
        ) {
            IfOutcome::Ifed => {
                ifed = true;
                state.modified = true;
            }
            IfOutcome::Break => return StepOutcome::Break,
        }
    } else {
        state.idx += 1;
    }
    state.instructions_processed += 1;
    capture_result(
        result,
        registers.local_data,
        code.code.code.len(),
        state.idx,
        state.instructions_processed,
    );
    if ifed {
        return StepOutcome::Break;
    }
    if let Some(jump) = registers.local_data.jump {
        match code.code.adr2pos(jump) {
            Ok(next_idx) => state.idx = next_idx,
            Err(_) => return StepOutcome::Break,
        }
    }
    StepOutcome::Next
}
