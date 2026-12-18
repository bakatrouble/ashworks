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

pub mod dispatch_late;
pub mod dispatch_more;
pub mod executing_helpers;
pub mod multiname_to_type;

pub use multiname_to_type::{default_verify, multiname_to_type};

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use abc::structured::{Abc, MethodBody};

use crate::flash::EcmaValue;
use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
use crate::flash::abc::avm2::exceptions::avm2_verify_error_exception::Avm2VerifyErrorException;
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
use super::instruction_definition::InstructionDefinition;
use super::localregs;
use super::stack;
use super::types;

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

    /// Bounds an arg-count operand by the body
    /// `max_stack` (FLEX-243 corpus bodies).
    ///
    /// Java translates loop `argCount` times popping the
    /// operand stack (`ConstructPropIns.translate` and
    /// siblings); a garbage u30 arg count therefore loops
    /// (and allocates) unboundedly in FFDec too, but only
    /// for bodies whose (also garbage) jump targets happen
    /// to be valid — Java's `adr2pos` ConvertException
    /// shields the rest. In valid bytecode every argument
    /// sits on the operand stack at once, so
    /// `arg_count <= max_stack` is a verifier invariant;
    /// exceeding it is malformed input, aborted here with
    /// the typed ConvertException failure the batch seams
    /// map per body. Bodies without a method body (script
    /// initializers) keep the Java loop unchanged.
    #[must_use]
    #[allow(
        clippy::panic,
        reason = "Java ConvertException port for malformed arg counts (see above)"
    )]
    pub fn checked_arg_count(&self, arg_count: i32) -> i32 {
        let count = arg_count.max(0);
        if let Some(body) = &self.method_body {
            let max_stack = i32::try_from(body.max_stack).unwrap_or(i32::MAX);
            if count > max_stack {
                panic!(
                    "ConvertException: arg count {count} exceeds body max stack {max_stack}"
                );
            }
        }
        count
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

    /// Whether the instruction exits the current block
    /// (Java `isExitInstruction`; default from the
    /// definition data).
    fn is_exit_instruction(&self) -> bool {
        self.definition().is_exit_instruction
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

    /// Coerce/convert target type (Java
    /// `CoerceOrConvertTypeIns.getTargetType`); `None`
    /// for non-coerce instructions.
    fn target_type(&self, _ctx: &InsTranslateCtx) -> Option<Box<dyn GraphTargetItem>> {
        None
    }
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

/// Java `InstructionDefinition.resolveMultiname`
/// (translate side): pops runtime name/namespace items
/// for runtime multinames and builds the full-multiname
/// item; the resolved name uses an empty
/// fully-qualified-names list, as upstream.
pub fn resolve_multiname_translate(
    ctx: &mut InsTranslateCtx,
    property: bool,
    multiname_index: i32,
) -> crate::flash::abc::avm2::model::full_multiname_avm2_item::FullMultinameAvm2Item {
    use crate::flash::abc::avm2::model::full_multiname_avm2_item::FullMultinameAvm2Item;

    ctx.stack.allow_swap(ctx.output);
    let mut name = None;
    let mut namespace = None;
    let mut resolved = None;
    let constants_rc = ctx.local_data.constants_avm2.clone();
    if let Some(constants) = &constants_rc
        && multiname_index > 0
        && multiname_index < constants.get_multiname_count()
    {
        if constants.multiname_needs_name(multiname_index) {
            name = Some(ctx.pop_required());
        }
        if constants.multiname_needs_ns(multiname_index) {
            namespace = Some(ctx.pop_required());
        }
        resolved = Some(constants.multiname_get_name(
            multiname_index,
            &ctx.local_data.used_deobfuscations,
            &[],
            true,
            true,
        ));
    }
    let mut item = FullMultinameAvm2Item::new(
        property,
        Some(ctx.ins_rc()),
        ctx.line_start_instruction.clone(),
        multiname_index,
        resolved,
        name,
    );
    item.namespace = namespace;
    item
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

        avm2_instructions::Coerce => Some(&types::coerce_ins::CoerceIns),
        avm2_instructions::CoerceA => Some(&types::coerce_a_ins::CoerceAIns),
        avm2_instructions::CoerceO => Some(&types::coerce_o_ins::CoerceOIns),
        avm2_instructions::CoerceS => Some(&types::coerce_s_ins::CoerceSIns),
        avm2_instructions::ConvertB => Some(&types::convert_b_ins::ConvertBIns),
        avm2_instructions::ConvertD => Some(&types::convert_d_ins::ConvertDIns),
        avm2_instructions::ConvertI => Some(&types::convert_i_ins::ConvertIIns),
        avm2_instructions::ConvertO => Some(&types::convert_o_ins::ConvertOIns),
        avm2_instructions::ConvertS => Some(&types::convert_s_ins::ConvertSIns),
        avm2_instructions::ConvertU => Some(&types::convert_u_ins::ConvertUIns),
        avm2_instructions::AsType => Some(&types::as_type_ins::AsTypeIns),
        avm2_instructions::AsTypeLate => Some(&types::as_type_late_ins::AsTypeLateIns),
        avm2_instructions::IsType => Some(&types::is_type_ins::IsTypeIns),
        avm2_instructions::IsTypeLate => Some(&types::is_type_late_ins::IsTypeLateIns),
        avm2_instructions::InstanceOf => Some(&types::instance_of_ins::InstanceOfIns),
        avm2_instructions::TypeOf => Some(&types::type_of_ins::TypeOfIns),
        avm2_instructions::ApplyType => Some(&types::apply_type_ins::ApplyTypeIns),

        avm2_instructions::IncLocal => Some(&localregs::inc_local_ins::IncLocalIns),
        avm2_instructions::IncLocalI => Some(&localregs::inc_local_i_ins::IncLocalIIns),
        avm2_instructions::DecLocal => Some(&localregs::dec_local_ins::DecLocalIns),
        avm2_instructions::DecLocalI => Some(&localregs::dec_local_i_ins::DecLocalIIns),
        avm2_instructions::Kill => Some(&localregs::kill_ins::KillIns),

        avm2_instructions::GetLocal => Some(&localregs::get_local_ins::GetLocalIns),
        avm2_instructions::GetLocal0 => Some(&localregs::get_local0_ins::GetLocal0Ins),
        avm2_instructions::GetLocal1 => Some(&localregs::get_local1_ins::GetLocal1Ins),
        avm2_instructions::GetLocal2 => Some(&localregs::get_local2_ins::GetLocal2Ins),
        avm2_instructions::GetLocal3 => Some(&localregs::get_local3_ins::GetLocal3Ins),
        avm2_instructions::SetLocal => Some(&localregs::set_local_ins::SetLocalIns),
        avm2_instructions::SetLocal0 => Some(&localregs::set_local0_ins::SetLocal0Ins),
        avm2_instructions::SetLocal1 => Some(&localregs::set_local1_ins::SetLocal1Ins),
        avm2_instructions::SetLocal2 => Some(&localregs::set_local2_ins::SetLocal2Ins),
        avm2_instructions::SetLocal3 => Some(&localregs::set_local3_ins::SetLocal3Ins),
        _ => dispatch_more::behavior_for_jumps_construction(code),
    }
}
