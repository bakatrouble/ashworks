// SPDX-License-Identifier: LGPL-3.0-or-later
//! `AVM2Code.execute` / `getRegisterCount` /
//! `getLocalRegTypes` / `initToSource` split from
//! `avm2_code` (Java method order preserved in docs).

use std::collections::HashMap;
use std::rc::Rc;

use ash_abc_core::structured::Abc;

use crate::flash::EcmaValue;
use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::avm2_runtime_info::Avm2RuntimeInfo;
use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
use crate::flash::abc::avm2::exceptions::avm2_verify_error_exception::Avm2VerifyErrorException;
use crate::flash::abc::avm2::instructions::avm2_instructions;
use crate::flash::abc::avm2::instructions::ins_behavior::behavior_for;
use crate::flash::abc::avm2::local_data_area::LocalDataArea;
use crate::graph::dotted_chain::DottedChain;

use super::Avm2Code;

impl Avm2Code {
    /// Java `execute(arguments, constants)`.
    pub fn execute(
        &self,
        arguments: HashMap<i32, EcmaValue>,
        constants: &Avm2ConstantPool,
    ) -> Result<Option<EcmaValue>, Avm2ExecutionException> {
        self.execute_with_runtime(arguments, constants, None)
    }

    /// Java `execute(arguments, constants, runtimeInfo)`.
    /// Java `null` (not executed) ports as `None`.
    pub fn execute_with_runtime(
        &self,
        arguments: HashMap<i32, EcmaValue>,
        constants: &Avm2ConstantPool,
        runtime_info: Option<Avm2RuntimeInfo>,
    ) -> Result<Option<EcmaValue>, Avm2ExecutionException> {
        let mut pos = 0i32;
        let mut lda = LocalDataArea::new();
        lda.method_name = Some("methodName".to_string());
        lda.local_registers = arguments;
        lda.runtime_info = runtime_info;

        for ins in &self.code {
            if ins.definition.code != avm2_instructions::CallSuperVoid {
                match behavior_for(ins.definition.code) {
                    Some(behavior) => {
                        behavior
                            .verify(&lda, constants, ins)
                            .map_err(|err| err.base)?;
                    }
                    None => {
                        super::super::instructions::ins_behavior::multiname_to_type::default_verify(
                            &ins.definition,
                            &lda,
                            constants,
                            ins,
                        )
                        .map_err(|err| err.base)?;
                    }
                }
            }
        }

        while pos >= 0 && usize::try_from(pos).unwrap_or(usize::MAX) < self.code.len() {
            let index = usize::try_from(pos).unwrap_or(0);
            let ins = &self.code[index];
            let executed = match behavior_for(ins.definition.code) {
                Some(behavior) => behavior.execute(&mut lda, constants, ins)?,
                None => false,
            };
            if !executed {
                return Ok(None);
            }

            if let Some(jump) = lda.jump {
                pos = match self.adr2pos(jump) {
                    Ok(next) => next,
                    Err(_) => {
                        return Err(Avm2VerifyErrorException::new(
                            crate::flash::abc::avm2::exceptions::avm2_verify_error_exception::BRANCH_TARGET_INVALID_INSTRUCTION,
                            lda.is_debug(),
                        )
                        .base);
                    }
                };
                lda.jump = None;
            } else {
                pos += 1;
            }

            if let Some(return_value) = lda.return_value.take() {
                return Ok(Some(return_value));
            }
        }

        Ok(Some(EcmaValue::Undefined))
    }

    /// Java `getRegisterCount`.
    #[must_use]
    pub fn get_register_count(&self) -> i32 {
        let mut max_register = -1;
        for ins in &self.code {
            let mut reg_id = -1;
            if super::super::instructions::localregs::set_local_type_ins::is_set_local_type(
                ins.definition.code,
            ) {
                // Register id via the base trait
                // dispatch (opcode families).
                reg_id = set_local_register_id(ins);
            }
            if super::super::instructions::localregs::get_local_type_ins::is_get_local_type(
                ins.definition.code,
            ) {
                reg_id = get_local_register_id(ins);
            }
            if reg_id > max_register {
                max_register = reg_id;
            }
        }
        max_register + 1
    }

    /// Java `getLocalRegTypes`.
    #[must_use]
    pub fn get_local_reg_types(
        &self,
        used_deobfuscations: &std::collections::HashSet<String>,
        abc: &Abc,
        constants: &Avm2ConstantPool,
        fully_qualified_names: &[DottedChain],
    ) -> crate::graph::fast_hasher::FastHashMap<i32, crate::graph::item_arena::ItemId> {
        use crate::flash::abc::avm2::instructions::ins_behavior::InsTranslateCtx;
        use crate::flash::abc::avm2::instructions::localregs::set_local_type_ins::is_set_local_type;
        use crate::flash::abc::avm2::instructions::types::coerce_or_convert_type_ins::is_coerce_or_convert_type;
        use crate::graph::model::local_data::LocalData;
        use crate::graph::scope_stack::ScopeStack;
        use crate::graph::translate_stack::TranslateStack;

        let _ = constants;
        let mut ret: crate::graph::fast_hasher::FastHashMap<i32, crate::graph::item_arena::ItemId> =
            crate::graph::fast_hasher::fast_hash_map();
        let mut prev: Option<
            &crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction,
        > = None;
        for ins in &self.code {
            if is_set_local_type(ins.definition.code)
                && let Some(prev_ins) = prev
                && is_coerce_or_convert_type(prev_ins.definition.code)
                && let Some(behavior) = behavior_for(prev_ins.definition.code)
            {
                // Java: ((CoerceOrConvertTypeIns)
                // prev.definition).getTargetType(...).
                // The port trait hook needs a ctx; a
                // throwaway one is built here.
                let abc_rc = Rc::new(abc.clone());
                let mut local_data = LocalData::new();
                local_data.abc = Some(abc_rc.clone());
                local_data.constants_avm2 = Some(Rc::new(Avm2ConstantPool::new(abc_rc.clone())));
                local_data
                    .used_deobfuscations
                    .clone_from(used_deobfuscations);
                local_data.fully_qualified_names = fully_qualified_names.to_vec();
                let mut stack = TranslateStack::new(None);
                let mut output: Vec<crate::graph::item_arena::ItemId> = Vec::new();
                let mut local_regs: crate::graph::fast_hasher::FastHashMap<
                    i32,
                    crate::graph::item_arena::ItemId,
                > = crate::graph::fast_hasher::fast_hash_map();
                let mut local_reg_types: crate::graph::fast_hasher::FastHashMap<
                    i32,
                    crate::graph::item_arena::ItemId,
                > = crate::graph::fast_hasher::fast_hash_map();
                let mut increasing = ScopeStack::allowing_empty();
                let mut local_scope = ScopeStack::allowing_empty();
                let mut max_temp = 0i32;
                let mut assignment_ips: crate::graph::fast_hasher::FastHashMap<i32, i32> =
                    crate::graph::fast_hasher::fast_hash_map();
                let ctx = InsTranslateCtx {
                    local_data: &mut local_data,
                    stack: &mut stack,
                    ins: Rc::new(prev_ins.clone()),
                    output: &mut output,
                    path: "",
                    line_start_instruction: None,
                    local_regs: &mut local_regs,
                    local_reg_types: &mut local_reg_types,
                    scope_stack: &mut increasing,
                    local_scope_stack: &mut local_scope,
                    method_body: None,
                    is_static: false,
                    ip: 0,
                    max_temp_index: &mut max_temp,
                    set_local_pos_to_get_local_pos: Rc::new(std::cell::RefCell::new(
                        crate::graph::fast_hasher::fast_hash_map(),
                    )),
                    bottom_set_locals: Rc::new(std::cell::RefCell::new(Vec::new())),
                    this_has_default_to_primitive: false,
                    local_reg_assignment_ips: &mut assignment_ips,
                    code: None,
                };
                if let Some(target) = behavior.target_type(&ctx) {
                    ret.insert(
                        set_local_register_id(ins),
                        crate::graph::item_arena::alloc_current(target),
                    );
                }
            }
            prev = Some(ins);
        }
        ret
    }

    /// Java `initToSource`: reset the subsource counter.
    pub fn init_to_source(&mut self) {
        self.to_source_count = 0;
    }
}

fn set_local_register_id(
    ins: &crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction,
) -> i32 {
    // Concrete behaviors are unit structs; the register
    // id derives from the opcode family (the same
    // mapping the SetLocalTypeIns subclasses expose).
    match ins.definition.code {
        avm2_instructions::SetLocal => ins.operands.first().copied().unwrap_or(0),
        avm2_instructions::SetLocal0 => 0,
        avm2_instructions::SetLocal1 => 1,
        avm2_instructions::SetLocal2 => 2,
        avm2_instructions::SetLocal3 => 3,
        _ => -1,
    }
}

fn get_local_register_id(
    ins: &crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction,
) -> i32 {
    match ins.definition.code {
        avm2_instructions::GetLocal => ins.operands.first().copied().unwrap_or(0),
        avm2_instructions::GetLocal0 => 0,
        avm2_instructions::GetLocal1 => 1,
        avm2_instructions::GetLocal2 => 2,
        avm2_instructions::GetLocal3 => 3,
        _ => -1,
    }
}
