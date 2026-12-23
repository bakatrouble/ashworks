// SPDX-License-Identifier: LGPL-3.0-or-later
//! Symbolic-execution phases of
//! `execute_instructions`: the code under edit,
//! the caller's register tracking, the translator
//! output state, and the execution cursor are
//! separate values passed to the free phase
//! functions here and in `walk_subst`.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use ash_abc_core::structured::{Abc, MethodBody};

use crate::flash::abc::avm2::avm2_code::Avm2Code;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::avm2_instructions as op;
use crate::flash::abc::avm2::instructions::if_type_ins::is_if_type;
use crate::flash::abc::avm2::instructions::ins_behavior::{InsTranslateCtx, behavior_for};
use crate::graph::fast_hasher::{FastHashMap, FastHashSet};
use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::ids_from_nodes;
use crate::graph::model::local_data::LocalDataParts;
use crate::graph::scope_stack::ScopeStack;
use crate::graph::translate_stack::TranslateStack;
use crate::ir::ExprRef;
use crate::ir::counters::increment_path_counter;
use crate::ir::node::Node;

use super::super::branch::{BranchOutcome, HandleBranchInputs, HandleBranchOutputs};
use super::super::replacements::InstructionReplacements;
use super::super::substitution_guard::SubstitutionGuard;
use super::super::{ResettableLocalRegs, required_pops};
use super::helpers::pop_instruction;
use super::walk_subst::SecondGet;
use super::walk_subst::{
    dup_top, inline_substitute, ok_check, pop_new_function, static_getlocal_first,
    static_getlocal_second,
};

const EXECUTION_LIMIT: i32 = 30000;

/// Outcome of one execution step.
enum ExecutionOutcome {
    Proceed,
    Continue,
    Break,
    Return((bool, i32)),
}

/// The instruction stream being rewritten, with
/// the method body its edits must stay mapped to
/// and the cached important-offset set.
pub struct CodeUnderEdit<'a, 'r> {
    pub(crate) replacements: &'a mut InstructionReplacements<'r>,
    pub(crate) body: &'a mut MethodBody,
    pub(crate) important_offsets: &'a mut Option<HashSet<i64>>,
}

/// Caller-owned register tracking driven by the
/// executor.
pub struct RegisterTracking<'a> {
    pub(crate) static_regs: &'a mut FastHashMap<i32, ItemId>,
    pub(crate) static_reg_ir: &'a mut HashMap<i32, ExprRef>,
    pub(crate) local_data: &'a mut LocalDataParts,
    pub(crate) registers: &'a mut ResettableLocalRegs,
}

/// Read-only inputs of one execution walk.
pub struct WalkInputs<'a> {
    pub(crate) abc: &'a Rc<Abc>,
    pub(crate) code_rc: &'a Rc<Avm2Code>,
    pub(crate) inline_ins: &'a [Avm2Instruction],
    pub(crate) jump_targets: &'a [i32],
    pub(crate) is_static: bool,
}

/// Translator output state owned by the walk:
/// operand stack, emitted items, register-type
/// tracking, scopes, and the substitution guard.
pub(crate) struct TranslationState {
    pub(crate) output: Vec<ItemId>,
    pub(crate) stack: TranslateStack,
    pub(crate) local_reg_types: FastHashMap<i32, ItemId>,
    pub(crate) local_reg_assignment_ips: FastHashMap<i32, i32>,
    pub(crate) scope_stack: ScopeStack,
    pub(crate) local_scope_stack: ScopeStack,
    pub(crate) max_temp_index: i32,
    pub(crate) set_local_pos_to_get_local_pos:
        Rc<std::cell::RefCell<FastHashMap<i32, FastHashSet<i32>>>>,
    pub(crate) bottom_set_locals: Rc<std::cell::RefCell<Vec<usize>>>,
    pub(crate) guard: SubstitutionGuard,
    pub(crate) body_rc: Rc<MethodBody>,
}

/// Execution cursor owned by the walk.
pub(crate) struct ExecutionCursor {
    pub(crate) execution_start: i32,
    pub(crate) idx: i32,
    pub(crate) instructions_processed: i32,
    pub(crate) linear_execution: bool,
    pub(crate) execution_path: Vec<i32>,
    pub(crate) path_invalidated: bool,
    pub(crate) min_changed_ip: i32,
}

/// Drives the execution loop.
pub(crate) fn run_execution(
    code: &mut CodeUnderEdit<'_, '_>,
    registers: &mut RegisterTracking<'_>,
    translation: &mut TranslationState,
    cursor: &mut ExecutionCursor,
    inputs: &WalkInputs<'_>,
) -> (bool, i32) {
    loop {
        increment_path_counter();
        let code_len = i32::try_from(code.replacements.code_ref().code.len()).unwrap_or(i32::MAX);
        if cursor.idx > code_len - 1 || cursor.idx < 0 {
            break;
        }
        if cursor.instructions_processed > EXECUTION_LIMIT {
            break;
        }
        let idx_usize = usize::try_from(cursor.idx).unwrap_or(usize::MAX);
        if code.replacements.has_branch(idx_usize) {
            break;
        }
        cursor.execution_path.push(cursor.idx);
        let mut ins = code.replacements.get(idx_usize);
        let def_code = ins.definition.code;
        let is_if_or_switch = is_if_type(def_code) || def_code == op::LookupSwitch;
        if !code.replacements.batch_branches() && is_if_or_switch {
            code.replacements.flush(&mut *code.body);
            translation.body_rc = Rc::new(code.body.clone());
            ins = code.replacements.get(idx_usize);
        }
        match execute_one_instruction(
            inputs,
            code,
            registers,
            translation,
            cursor,
            &mut ins,
            def_code,
        ) {
            ExecutionOutcome::Proceed => {
                cursor.instructions_processed += 1;
            }
            ExecutionOutcome::Continue => {}
            ExecutionOutcome::Break => break,
            ExecutionOutcome::Return(value) => return value,
        }
    }
    (false, -1)
}

/// Required-pops check + behavior translation;
/// `false` stops the walk with failure.
fn translate_ins(
    inputs: &WalkInputs<'_>,
    registers: &mut RegisterTracking<'_>,
    translation: &mut TranslationState,
    cursor: &ExecutionCursor,
    ins: &Avm2Instruction,
    def_code: i32,
) -> bool {
    let required = required_pops(ins, Some(inputs.abc));
    if i32::try_from(translation.stack.size()).unwrap_or(i32::MAX) < required {
        return false;
    }
    {
        let taken = translation
            .stack
            .take_connected_output()
            .unwrap_or_default();
        let mut combined = ids_from_nodes(taken);
        combined.append(&mut translation.output);
        let combined = combined.into_iter().map(Node::from_id).collect();
        translation.stack.set_connected_output(0, combined, None);
    }
    {
        let mut ctx = InsTranslateCtx {
            local_data: &mut *registers.local_data,
            stack: &mut translation.stack,
            ins: Rc::new(ins.dup()),
            output: &mut translation.output,
            path: "",
            line_start_instruction: None,
            local_regs: registers.registers.map_mut(),
            local_reg_types: &mut translation.local_reg_types,
            scope_stack: &mut translation.scope_stack,
            local_scope_stack: &mut translation.local_scope_stack,
            method_body: Some(translation.body_rc.clone()),
            is_static: inputs.is_static,
            ip: cursor.idx,
            max_temp_index: &mut translation.max_temp_index,
            set_local_pos_to_get_local_pos: translation.set_local_pos_to_get_local_pos.clone(),
            bottom_set_locals: translation.bottom_set_locals.clone(),
            this_has_default_to_primitive: true,
            local_reg_assignment_ips: &mut translation.local_reg_assignment_ips,
            code: Some(inputs.code_rc.clone()),
        };
        if let Some(behavior) = behavior_for(def_code) {
            behavior.translate(&mut ctx);
        }
    }
    if let Some(restored) = translation.stack.take_connected_output() {
        let mut restored = ids_from_nodes(restored);
        restored.append(&mut translation.output);
        translation.output = restored;
    }
    true
}

/// One execution step over `ins`.
fn execute_one_instruction(
    inputs: &WalkInputs<'_>,
    code: &mut CodeUnderEdit<'_, '_>,
    registers: &mut RegisterTracking<'_>,
    translation: &mut TranslationState,
    cursor: &mut ExecutionCursor,
    ins: &mut Avm2Instruction,
    def_code: i32,
) -> ExecutionOutcome {
    // Computed from the pre-step opcode, matching
    // the caller's branch-flush decision.
    let is_if_or_switch = is_if_type(def_code) || def_code == op::LookupSwitch;
    dup_top(registers, translation, def_code);
    if pop_new_function(code, translation, cursor, ins, def_code) {
        return ExecutionOutcome::Continue;
    }
    if !translate_ins(inputs, registers, translation, cursor, ins, def_code) {
        return ExecutionOutcome::Return((false, -1));
    }
    inline_substitute(code, registers, translation, cursor, inputs, ins, def_code);
    if !static_getlocal_first(code, registers, translation, cursor, inputs, ins, def_code) {
        return ExecutionOutcome::Return((false, -1));
    }
    let def_code = ins.definition.code;
    if !ok_check(translation, def_code) {
        return ExecutionOutcome::Break;
    }
    match static_getlocal_second(code, registers, translation, cursor.idx, ins, def_code) {
        SecondGet::Proceed => {}
        SecondGet::Break => return ExecutionOutcome::Break,
        SecondGet::Return => return ExecutionOutcome::Return((false, -1)),
    }
    // Advance tail: pop replacement, jump following,
    // branch handling, or straight-line step.
    let idx_usize = usize::try_from(cursor.idx).unwrap_or(usize::MAX);
    if def_code == op::Pop {
        if let Some(pop) = pop_instruction(ins.get_address()) {
            code.replacements.put(idx_usize, pop);
        }
        cursor.min_changed_ip = cursor.min_changed_ip.min(cursor.idx);
        cursor.idx += 1;
        return ExecutionOutcome::Proceed;
    }
    if def_code == op::Jump {
        cursor.linear_execution = false;
        return match code
            .replacements
            .code_ref()
            .adr2pos_nearest(ins.get_target_address(), true)
        {
            Ok(pos) => {
                cursor.idx = pos;
                ExecutionOutcome::Proceed
            }
            Err(_) => ExecutionOutcome::Return((false, -1)),
        };
    }
    if is_if_or_switch {
        let outcome = super::super::branch::handle_branch(
            &mut translation.stack,
            &HandleBranchInputs {
                abc: inputs.abc,
                local_data: registers.local_data,
                ins,
                idx: cursor.idx,
                execution_start: cursor.execution_start,
                linear_execution: cursor.linear_execution,
                path_invalidated: cursor.path_invalidated,
                execution_path: &cursor.execution_path,
            },
            &mut HandleBranchOutputs {
                replacements: code.replacements,
                important_offsets: code.important_offsets,
                body: &mut *code.body,
            },
        );
        return match outcome {
            BranchOutcome::FoldedReturn => ExecutionOutcome::Return((false, -1)),
            BranchOutcome::EagerChanged(new_min) => {
                cursor.min_changed_ip = cursor.min_changed_ip.min(new_min);
                ExecutionOutcome::Return((true, cursor.min_changed_ip))
            }
        };
    }
    cursor.idx += 1;
    ExecutionOutcome::Proceed
}
