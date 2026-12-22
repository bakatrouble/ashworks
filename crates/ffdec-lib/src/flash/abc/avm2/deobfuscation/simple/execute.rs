// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `AVM2DeobfuscatorSimple.executeInstructions`
//! (symbolic execution folding constant branches;
//! see `super` module doc for deviations).

use std::collections::{HashMap, HashSet};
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

use super::super::simple_old::{is_get_local, is_set_local, register_id};
use super::{
    EXECUTION_LIMIT, ExecutionResult, deobfuscate_pop_instruction, is_not_compile_time, is_ok_code,
    make_push_ecma,
};
use crate::ir::counters::add_path_step;

/// Whether `ins` is the inline instruction
/// (structural address + opcode match; module doc).
fn is_inline(inline_ins: Option<&Avm2Instruction>, ins: &Avm2Instruction) -> bool {
    inline_ins.is_some_and(|candidate| {
        candidate.get_address() == ins.get_address()
            && candidate.definition.code == ins.definition.code
    })
}

/// Arguments for [`execute_instructions`].
pub struct ExecuteInstructionsArgs<'a1, 'a2, 'a3, 'a4, 'a5, 'a6, 'a7, S> {
    pub static_regs: &'a1 mut HashMap<i32, EcmaValue, S>,
    pub code: &'a2 mut Avm2Code,
    pub body: &'a3 mut MethodBody,
    pub abc: &'a4 Rc<Abc>,
    pub local_data: &'a5 mut LocalDataArea,
    pub start_idx: i32,
    pub end_idx: i32,
    pub result: Option<&'a6 mut ExecutionResult>,
    pub inline_ins: Option<&'a7 Avm2Instruction>,
}

#[expect(
    clippy::cognitive_complexity,
    clippy::too_many_lines,
    reason = "threaded values cross call layers unchanged; no bundle covers this working set"
)]
#[must_use]
pub fn execute_instructions<S: std::hash::BuildHasher>(
    args: ExecuteInstructionsArgs<'_, '_, '_, '_, '_, '_, '_, S>,
) -> bool {
    let ExecuteInstructionsArgs {
        static_regs,
        code,
        body,
        abc,
        local_data,
        start_idx,
        end_idx,
        mut result,
        inline_ins,
    } = args;
    let constants = Avm2ConstantPool::new(abc.clone());
    let refs: HashSet<i64> = code.get_important_offsets(Some(body), false);
    let mut modified = false;
    let mut instructions_processed: i32 = 0;
    let mut idx = start_idx;
    loop {
        add_path_step();
        if idx > end_idx {
            break;
        }
        if instructions_processed > EXECUTION_LIMIT {
            break;
        }
        let idx_usize = usize::try_from(idx).unwrap_or(usize::MAX);
        let Some(current) = code.code.get(idx_usize).map(Avm2Instruction::dup) else {
            break;
        };
        if instructions_processed > 0 && refs.contains(&current.get_address()) {
            break;
        }
        modified |= code.inline_jump_exit();
        let mut ins = current;
        let mut def_code = ins.definition.code;

        // Inline setlocal: record the register value
        // and replace with a deobfuscate pop.
        if is_inline(inline_ins, &ins) && is_set_local(def_code) {
            let reg_id = register_id(&ins);
            if let Some(value) = local_data.local_registers.get(&reg_id).cloned() {
                static_regs.insert(reg_id, value);
            }
            let pop = deobfuscate_pop_instruction(0);
            code.replace_instruction(idx, pop, Some(body));
            modified = true;
            // Java keeps the original instruction for the
            // checks/execute below (the setlocal still
            // executes against the data area).
        }

        // Static getlocal: replace with a push of the
        // known value (execution below then pushes it).
        if is_get_local(def_code) {
            let reg_id = register_id(&ins);
            if let Some(value) = static_regs.get(&reg_id).cloned() {
                let Some(pushins) = make_push_ecma(abc, &value) else {
                    break;
                };
                code.replace_instruction(idx, pushins, Some(body));
                modified = true;
                ins = code.code[idx_usize].dup();
                def_code = ins.definition.code;
            }
        }

        // newfunction + pop: drop both.
        if def_code == op::NewFunction
            && idx_usize + 1 < code.code.len()
            && code.code[idx_usize + 1].definition.code == op::Pop
        {
            code.remove_instruction(idx + 1, Some(body));
            code.remove_instruction(idx, Some(body));
            modified = true;
            continue;
        }

        let behavior = behavior_for(def_code);
        let not_compile_supported = match behavior {
            Some(behavior) => behavior.is_not_compile_time_supported(),
            None => false,
        };
        if !not_compile_supported && !is_ok_code(def_code) {
            break;
        }

        if def_code != op::NewFunction {
            let required = behavior.map_or(0, |b| b.stack_pop_count(&ins, Some(abc)));
            if i32::try_from(local_data.operand_stack.len()).unwrap_or(i32::MAX) < required {
                break;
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
                    break;
                }
            }
            let scope_delta = behavior.map_or(0, |b| b.scope_stack_delta(&ins, Some(abc)));
            if i32::try_from(local_data.scope_stack.len()).unwrap_or(i32::MAX) < -scope_delta {
                break;
            }
            local_data.jump = None;
            let supported = behavior
                .and_then(|b| b.execute(local_data, &constants, &ins).ok())
                .unwrap_or(false);
            if !supported {
                break;
            }
        }

        let mut ifed = false;
        if is_if_type(def_code) && def_code != op::Jump {
            let target_address = ins.get_target_address();
            let Ok(target_idx) = code.adr2pos(target_address) else {
                break;
            };
            let target_idx_usize = usize::try_from(target_idx).unwrap_or(usize::MAX);
            let Some(target_ins) = code.code.get(target_idx_usize) else {
                break;
            };
            let target_addr = target_ins.get_address();
            let stack_delta = behavior.map_or(0, |b| {
                b.stack_push_count(&ins, Some(abc)) - b.stack_pop_count(&ins, Some(abc))
            });
            let stack_count = -stack_delta;
            if local_data.jump.is_some() {
                // Taken branch: replace with a jump to the
                // target and pop the condition operands.
                // (Java mutates the inserted jump's operand
                // after replaceInstruction; the port computes
                // it beforehand — the jump is 4 bytes and
                // replace keeps the old address.)
                let probe = Avm2Instruction::new_with_code(0, op::Jump, vec![0]);
                let jump_length = i64::from(probe.get_bytes_length());
                let operand =
                    i32::try_from(target_addr - ins.get_address() - jump_length).unwrap_or(0);
                let jump = Avm2Instruction::new_with_code(0, op::Jump, vec![operand]);
                code.replace_instruction(idx, jump, Some(body));
                for _ in 0..stack_count {
                    let pop = deobfuscate_pop_instruction(ins.get_address());
                    code.insert_instruction_mapped(idx, pop, true, Some(body));
                }
                let jump_pos = idx + stack_count;
                let jump_pos_usize = usize::try_from(jump_pos).unwrap_or(usize::MAX);
                let Some(stored_jump) = code.code.get(jump_pos_usize).map(Avm2Instruction::dup)
                else {
                    break;
                };
                match code.adr2pos(stored_jump.get_target_address()) {
                    Ok(next_idx) => idx = next_idx,
                    Err(_) => break,
                }
            } else {
                // Fallen through: replace with deobfuscate
                // pops for the condition operands.
                let pop = deobfuscate_pop_instruction(ins.get_address());
                code.replace_instruction(idx, pop, Some(body));
                for _ in 1..stack_count {
                    let pop = deobfuscate_pop_instruction(ins.get_address());
                    code.insert_instruction_mapped(idx, pop, true, Some(body));
                }
                idx += 1;
            }
            modified = true;
            ifed = true;
        } else {
            idx += 1;
        }
        instructions_processed += 1;

        if let Some(result_ref) = result.as_deref_mut()
            && local_data
                .operand_stack
                .iter()
                .all(|value| !is_not_compile_time(value))
        {
            result_ref.idx = if idx == i32::try_from(code.code.len()).unwrap_or(i32::MAX) {
                idx - 1
            } else {
                idx
            };
            result_ref.instructions_processed = instructions_processed;
            result_ref.stack.clone_from(&local_data.operand_stack);
        }

        if ifed {
            break;
        }
        if let Some(jump) = local_data.jump {
            match code.adr2pos(jump) {
                Ok(next_idx) => idx = next_idx,
                Err(_) => break,
            }
        }
    }
    modified
}
