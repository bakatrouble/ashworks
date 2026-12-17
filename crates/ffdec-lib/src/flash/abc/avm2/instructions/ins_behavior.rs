// SPDX-License-Identifier: LGPL-3.0-or-later
//! Per-opcode behavior port layer (split of the
//! `InstructionDefinition` behavior methods):
//! Java `*Ins` classes carry both the definition data
//! (ported as the generated table in
//! `generated/definition_table.rs`) and the
//! `translate`/`execute`/`verify` overrides. The port
//! keeps the data table and puts each `*Ins.java` file
//! in its own module under the package folders here,
//! implementing [`InsBehavior`]; [`behavior_for`]
//! dispatches by opcode. The default `verify` ports
//! `InstructionDefinition.verify`; the `translate`
//! context bundles the ported `AVM2LocalData` fields
//! the simple `translate(AVM2LocalData, ...)`
//! overrides read (the `AbcIndexing` field lands with
//! that slice).

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use abc::structured::{Abc, MethodBody};

use crate::flash::EcmaValue;
use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
use crate::flash::abc::avm2::exceptions::avm2_verify_error_exception::{
    Avm2VerifyErrorException, CPOOL_INDEX_OUT_OF_RANGE,
};
use crate::flash::abc::avm2::local_data_area::LocalDataArea;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::local_data::LocalData;
use crate::graph::scope_stack::ScopeStack;
use crate::graph::translate_stack::TranslateStack;

use super::arithmetic;
use super::avm2_instruction::Avm2Instruction;
use super::avm2_instructions;
use super::bitwise;
use super::comparison;
use super::generated::definition_table::{
    DAT_DECIMAL_INDEX, DAT_DOUBLE_INDEX, DAT_FLOAT_INDEX, DAT_FLOAT4_INDEX, DAT_INT_INDEX,
    DAT_MULTINAME_INDEX, DAT_NAMESPACE_INDEX, DAT_STRING_INDEX, DAT_UINT_INDEX,
};
use super::instruction_definition::InstructionDefinition;
use super::stack;

/// Translation context for one instruction (Java
/// `translate(AVM2LocalData, TranslateStack,
/// AVM2Instruction, List<GraphTargetItem>, String)`
/// parameters, with the AVM2LocalData fields the
/// simple overrides read).
pub struct InsTranslateCtx<'a> {
    /// Printing local data (Java `AVM2LocalData` base
    /// fields: constants, ABC, names, versions).
    pub local_data: &'a mut LocalData,
    /// Operand stack (Java `stack`).
    pub stack: &'a mut TranslateStack,
    /// Current instruction (Java `ins`).
    pub ins: Rc<Avm2Instruction>,
    /// Output item list (Java `output`).
    pub output: &'a mut Vec<Box<dyn GraphTargetItem>>,
    /// Debug path (Java `path`).
    pub path: &'a str,
    /// Line-start instruction (Java
    /// `localData.lineStartInstruction`).
    pub line_start_instruction: Option<Rc<Avm2Instruction>>,
    /// Local register items (Java `localRegs`).
    pub local_regs: &'a mut HashMap<i32, Box<dyn GraphTargetItem>>,
    /// Local register types (Java `localRegTypes`).
    pub local_reg_types: &'a mut HashMap<i32, Box<dyn GraphTargetItem>>,
    /// Scope stack (Java `scopeStack`).
    pub scope_stack: &'a mut ScopeStack,
    /// Local scope stack (Java `localScopeStack`).
    pub local_scope_stack: &'a mut ScopeStack,
    /// Method body (Java `methodBody`).
    pub method_body: Option<Rc<MethodBody>>,
    /// Static operation (Java `isStatic`).
    pub is_static: bool,
    /// Instruction pointer (Java `ip`).
    pub ip: i32,
    /// Max temp index cell (Java `maxTempIndex`).
    pub max_temp_index: &'a mut i32,
    /// Setlocal-to-getlocal usage positions (Java
    /// `setLocalPosToGetLocalPos`).
    pub set_local_pos_to_get_local_pos: Rc<RefCell<HashMap<i32, HashSet<i32>>>>,
    /// Bottom-stack setlocals by data-pointer key
    /// (Java `bottomSetLocals` identity set).
    pub bottom_set_locals: Rc<RefCell<Vec<usize>>>,
    /// This-has-default-to-primitive (Java
    /// `thisHasDefaultToPrimitive`).
    pub this_has_default_to_primitive: bool,
    /// Local register assignment IPs (Java
    /// `localRegAssignmentIps`).
    pub local_reg_assignment_ips: &'a mut HashMap<i32, i32>,
    /// Whole instruction list (Java `localData.code`).
    pub code: Option<Rc<crate::flash::abc::avm2::avm2_code::Avm2Code>>,
}

impl InsTranslateCtx<'_> {
    /// Pops a required operand (Java `stack.pop()`
    /// assumed non-empty with a path set).
    #[allow(
        clippy::expect_used,
        reason = "Java stack.pop() assumes a non-empty operand stack"
    )]
    pub fn pop_required(&mut self) -> Box<dyn GraphTargetItem> {
        self.stack
            .pop()
            .expect("operand stack underflow in instruction translate")
    }

    /// The current instruction (Java `ins` field
    /// accesses in simple translates).
    #[must_use]
    pub fn ins_rc(&self) -> Rc<Avm2Instruction> {
        self.ins.clone()
    }

    /// Operand `index` of the current instruction
    /// (Java `ins.operands[index]`; 0 when missing —
    /// Java would throw).
    #[must_use]
    pub fn operand(&self, index: usize) -> i32 {
        self.ins.operands.get(index).copied().unwrap_or(0)
    }
}

/// Per-opcode behavior (Java `*Ins` overrides of
/// `InstructionDefinition`).
pub trait InsBehavior: Send + Sync {
    /// Definition data (Java constructor super call).
    fn definition(&self) -> InstructionDefinition;

    /// Translates to graph items (Java simple
    /// `translate`).
    fn translate(&self, _ctx: &mut InsTranslateCtx) {}

    /// Executes one instruction against the runtime
    /// operand stack (Java `execute`); default returns
    /// false ("not executed") as upstream.
    fn execute(
        &self,
        _lda: &mut LocalDataArea,
        _constants: &Avm2ConstantPool,
        _ins: &Avm2Instruction,
    ) -> Result<bool, Avm2ExecutionException> {
        Ok(false)
    }

    /// Verifies the instruction (Java `verify`;
    /// default ports `InstructionDefinition.verify`).
    fn verify(
        &self,
        lda: &LocalDataArea,
        constants: &Avm2ConstantPool,
        ins: &Avm2Instruction,
    ) -> Result<(), Avm2VerifyErrorException> {
        default_verify(&self.definition(), lda, constants, ins)
    }

    /// Stack pops (Java `getStackPopCount`).
    fn stack_pop_count(&self, _ins: &Avm2Instruction, _abc: Option<&Abc>) -> i32 {
        self.definition().stack_pop
    }

    /// Stack pushes (Java `getStackPushCount`).
    fn stack_push_count(&self, _ins: &Avm2Instruction, _abc: Option<&Abc>) -> i32 {
        self.definition().stack_push
    }

    /// Whether the instruction cannot be statically
    /// computed (Java `isNotCompileTimeSupported`).
    fn is_not_compile_time_supported(&self) -> bool {
        false
    }

    /// Scope stack delta (Java `getScopeStackDelta`).
    fn scope_stack_delta(&self, _ins: &Avm2Instruction, _abc: Option<&Abc>) -> i32 {
        0
    }
}

/// Default verify (Java `InstructionDefinition.verify`):
/// constant-pool index range checks per DAT operand
/// type. Note the upstream namespace/float float4/
/// decimal branches mistakenly report the string count
/// in the message params — preserved as written.
pub fn default_verify(
    definition: &InstructionDefinition,
    lda: &LocalDataArea,
    constants: &Avm2ConstantPool,
    ins: &Avm2Instruction,
) -> Result<(), Avm2VerifyErrorException> {
    for (i, operand_type) in definition.operands.iter().enumerate() {
        let idx = ins.operands.get(i).copied().unwrap_or(0);
        let count = match *operand_type {
            DAT_MULTINAME_INDEX => Some(constants.get_multiname_count()),
            DAT_DOUBLE_INDEX => Some(constants.get_double_count()),
            DAT_INT_INDEX => Some(constants.get_int_count()),
            DAT_UINT_INDEX => Some(constants.get_uint_count()),
            DAT_STRING_INDEX => Some(constants.get_string_count()),
            DAT_NAMESPACE_INDEX => Some(constants.get_namespace_count()),
            DAT_FLOAT_INDEX => Some(constants.get_float_count()),
            DAT_FLOAT4_INDEX => Some(constants.get_float4_count()),
            DAT_DECIMAL_INDEX => Some(constants.get_decimal_count()),
            _ => None,
        };
        if let Some(count) = count
            && (idx <= 0 || idx >= count)
        {
            let reported = if matches!(
                *operand_type,
                DAT_NAMESPACE_INDEX | DAT_FLOAT_INDEX | DAT_FLOAT4_INDEX | DAT_DECIMAL_INDEX
            ) {
                constants.get_string_count()
            } else {
                count
            };
            return Err(Avm2VerifyErrorException::with_params(
                CPOOL_INDEX_OUT_OF_RANGE,
                lda.is_debug(),
                &[idx.to_string(), reported.to_string()],
            ));
        }
    }
    Ok(())
}

/// Pops runtime name/namespace operands a multiname
/// needs (Java `InstructionDefinition.resolveMultiname`
/// execute-side helper).
pub fn resolve_multiname_lda(
    lda: &mut LocalDataArea,
    constants: &Avm2ConstantPool,
    multiname_index: i32,
) {
    if multiname_index > 0 && multiname_index < constants.get_multiname_count() {
        if constants.multiname_needs_name(multiname_index) {
            lda.operand_stack.pop();
        }
        if constants.multiname_needs_ns(multiname_index) {
            lda.operand_stack.pop();
        }
    }
}

/// Required stack size for a multiname (Java
/// `getMultinameRequiredStackSize`).
#[must_use]
pub fn multiname_required_stack_size(constants: &Avm2ConstantPool, multiname_index: i32) -> i32 {
    let mut res = 0;
    if multiname_index > 0 && multiname_index < constants.get_multiname_count() {
        if constants.multiname_needs_name(multiname_index) {
            res += 1;
        }
        if constants.multiname_needs_ns(multiname_index) {
            res += 1;
        }
    }
    res
}

/// Pops one execution operand (Java
/// `lda.operandStack.pop()`).
#[must_use]
pub fn pop_operand(lda: &mut LocalDataArea) -> EcmaValue {
    lda.operand_stack.pop().unwrap_or(EcmaValue::Undefined)
}

/// Behavior for an opcode byte (Java
/// `instructionSet[code]` dispatch); `None` until the
/// opcode's package ports.
#[must_use]
pub fn behavior_for(code: i32) -> Option<&'static dyn InsBehavior> {
    match code {
        avm2_instructions::Add => Some(&arithmetic::add_ins::AddIns),
        avm2_instructions::AddI => Some(&arithmetic::add_i_ins::AddIIns),
        avm2_instructions::Subtract => Some(&arithmetic::subtract_ins::SubtractIns),
        avm2_instructions::SubtractI => Some(&arithmetic::subtract_i_ins::SubtractIIns),
        avm2_instructions::Multiply => Some(&arithmetic::multiply_ins::MultiplyIns),
        avm2_instructions::MultiplyI => Some(&arithmetic::multiply_i_ins::MultiplyIIns),
        avm2_instructions::Divide => Some(&arithmetic::divide_ins::DivideIns),
        avm2_instructions::Modulo => Some(&arithmetic::modulo_ins::ModuloIns),
        avm2_instructions::Negate => Some(&arithmetic::negate_ins::NegateIns),
        avm2_instructions::NegateI => Some(&arithmetic::negate_i_ins::NegateIIns),
        avm2_instructions::Increment => Some(&arithmetic::increment_ins::IncrementIns),
        avm2_instructions::IncrementI => Some(&arithmetic::increment_i_ins::IncrementIIns),
        avm2_instructions::Decrement => Some(&arithmetic::decrement_ins::DecrementIns),
        avm2_instructions::DecrementI => Some(&arithmetic::decrement_i_ins::DecrementIIns),
        avm2_instructions::Not => Some(&arithmetic::not_ins::NotIns),

        avm2_instructions::BitAnd => Some(&bitwise::bit_and_ins::BitAndIns),
        avm2_instructions::BitOr => Some(&bitwise::bit_or_ins::BitOrIns),
        avm2_instructions::BitXor => Some(&bitwise::bit_xor_ins::BitXorIns),
        avm2_instructions::BitNot => Some(&bitwise::bit_not_ins::BitNotIns),
        avm2_instructions::LShift => Some(&bitwise::lshift_ins::LShiftIns),
        avm2_instructions::RShift => Some(&bitwise::rshift_ins::RShiftIns),
        avm2_instructions::URShift => Some(&bitwise::urshift_ins::URShiftIns),
        avm2_instructions::Equals => Some(&comparison::equals_ins::EqualsIns),
        avm2_instructions::StrictEquals => Some(&comparison::strict_equals_ins::StrictEqualsIns),
        avm2_instructions::LessThan => Some(&comparison::less_than_ins::LessThanIns),
        avm2_instructions::LessEquals => Some(&comparison::less_equals_ins::LessEqualsIns),
        avm2_instructions::GreaterThan => Some(&comparison::greater_than_ins::GreaterThanIns),
        avm2_instructions::GreaterEquals => Some(&comparison::greater_equals_ins::GreaterEqualsIns),
        avm2_instructions::Dup => Some(&stack::dup_ins::DupIns),
        avm2_instructions::Pop => Some(&stack::pop_ins::PopIns),
        avm2_instructions::PopScope => Some(&stack::pop_scope_ins::PopScopeIns),
        avm2_instructions::PushScope => Some(&stack::push_scope_ins::PushScopeIns),
        avm2_instructions::PushWith => Some(&stack::push_with_ins::PushWithIns),
        avm2_instructions::Swap => Some(&stack::swap_ins::SwapIns),
        avm2_instructions::PushInt => Some(&stack::push_int_ins::PushIntIns),
        avm2_instructions::PushUInt => Some(&stack::push_uint_ins::PushUIntIns),
        avm2_instructions::PushDouble => Some(&stack::push_double_ins::PushDoubleIns),
        avm2_instructions::PushString => Some(&stack::push_string_ins::PushStringIns),
        avm2_instructions::PushByte => Some(&stack::push_byte_ins::PushByteIns),
        avm2_instructions::PushShort => Some(&stack::push_short_ins::PushShortIns),
        avm2_instructions::PushTrue => Some(&stack::push_true_ins::PushTrueIns),
        avm2_instructions::PushFalse => Some(&stack::push_false_ins::PushFalseIns),
        avm2_instructions::PushNull => Some(&stack::push_null_ins::PushNullIns),
        avm2_instructions::PushUndefined => Some(&stack::push_undefined_ins::PushUndefinedIns),
        avm2_instructions::PushNan => Some(&stack::push_nan_ins::PushNanIns),
        avm2_instructions::PushNamespace => Some(&stack::push_namespace_ins::PushNamespaceIns),
        _ => None,
    }
}
