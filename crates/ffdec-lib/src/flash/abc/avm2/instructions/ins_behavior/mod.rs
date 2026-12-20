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
pub mod ir_helpers;
pub mod multiname_size;
pub mod multiname_to_type;

pub use multiname_size::{multiname_required_stack_size, multiname_required_stack_size_abc};
pub use multiname_to_type::{default_verify, multiname_to_type};

use std::cell::RefCell;
use std::rc::Rc;

use ash_abc_core::structured::{Abc, MethodBody};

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
    pub local_regs:
        &'a mut crate::graph::fast_hasher::FastHashMap<i32, std::rc::Rc<dyn GraphTargetItem>>,
    /// Local register types (Java `localRegTypes`).
    pub local_reg_types:
        &'a mut crate::graph::fast_hasher::FastHashMap<i32, Box<dyn GraphTargetItem>>,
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
    pub set_local_pos_to_get_local_pos: Rc<
        RefCell<
            crate::graph::fast_hasher::FastHashMap<
                i32,
                crate::graph::fast_hasher::FastHashSet<i32>,
            >,
        >,
    >,
    /// Bottom-stack setlocals by source-address key
    /// (Java `bottomSetLocals` identity set).
    pub bottom_set_locals: Rc<RefCell<Vec<usize>>>,
    /// This-has-default-to-primitive (Java
    /// `thisHasDefaultToPrimitive`).
    pub this_has_default_to_primitive: bool,
    /// Local register assignment IPs (Java
    /// `localRegAssignmentIps`).
    pub local_reg_assignment_ips: &'a mut crate::graph::fast_hasher::FastHashMap<i32, i32>,
    /// Whole instruction list (Java `localData.code`).
    pub code: Option<Rc<crate::flash::abc::avm2::avm2_code::Avm2Code>>,
}

impl InsTranslateCtx<'_> {
    /// Pops a required operand (Java `stack.pop()`
    /// assumed non-empty with a path set).
    #[expect(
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

    /// Bounds an arg-count operand by the body `max_stack`
    ///: Java arg loops pop `argCount` times, so a
    /// garbage u30 count loops unboundedly where jump targets
    /// happen valid. Valid bytecode keeps all arguments on the
    /// stack at once (`arg_count <= max_stack`); exceeding it
    /// is malformed input, aborted typed per body (batch seams).
    /// No method body keeps the Java loop unchanged.
    #[must_use]
    pub fn checked_arg_count(&self, arg_count: i32) -> i32 {
        let count = arg_count.max(0);
        if let Some(body) = &self.method_body {
            let max_stack = i32::try_from(body.max_stack).unwrap_or(i32::MAX);
            assert!(
                count <= max_stack,
                "ConvertException: arg count {count} exceeds body max stack {max_stack}"
            );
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

        avm2_instructions::BitAnd => Some(&bitwise::BitwiseBehavior::BitAndIns),
        avm2_instructions::BitOr => Some(&bitwise::BitwiseBehavior::BitOrIns),
        avm2_instructions::BitXor => Some(&bitwise::BitwiseBehavior::BitXorIns),
        avm2_instructions::BitNot => Some(&bitwise::BitwiseBehavior::BitNotIns),
        avm2_instructions::LShift => Some(&bitwise::BitwiseBehavior::LShiftIns),
        avm2_instructions::RShift => Some(&bitwise::BitwiseBehavior::RShiftIns),
        avm2_instructions::URShift => Some(&bitwise::BitwiseBehavior::URShiftIns),
        avm2_instructions::Equals => Some(&comparison::ComparisonBehavior::EqualsIns),
        avm2_instructions::StrictEquals => Some(&comparison::ComparisonBehavior::StrictEqualsIns),
        avm2_instructions::LessThan => Some(&comparison::ComparisonBehavior::LessThanIns),
        avm2_instructions::LessEquals => Some(&comparison::ComparisonBehavior::LessEqualsIns),
        avm2_instructions::GreaterThan => Some(&comparison::ComparisonBehavior::GreaterThanIns),
        avm2_instructions::GreaterEquals => Some(&comparison::ComparisonBehavior::GreaterEqualsIns),
        avm2_instructions::Dup => Some(&stack::StackBehavior::DupIns),
        avm2_instructions::Pop => Some(&stack::StackBehavior::PopIns),
        avm2_instructions::PopScope => Some(&stack::StackBehavior::PopScopeIns),
        avm2_instructions::PushScope => Some(&stack::StackBehavior::PushScopeIns),
        avm2_instructions::PushWith => Some(&stack::StackBehavior::PushWithIns),
        avm2_instructions::Swap => Some(&stack::StackBehavior::SwapIns),
        avm2_instructions::PushInt => Some(&stack::StackBehavior::PushIntIns),
        avm2_instructions::PushUInt => Some(&stack::StackBehavior::PushUIntIns),
        avm2_instructions::PushDouble => Some(&stack::StackBehavior::PushDoubleIns),
        avm2_instructions::PushString => Some(&stack::StackBehavior::PushStringIns),
        avm2_instructions::PushByte => Some(&stack::StackBehavior::PushByteIns),
        avm2_instructions::PushShort => Some(&stack::StackBehavior::PushShortIns),
        avm2_instructions::PushTrue => Some(&stack::StackBehavior::PushTrueIns),
        avm2_instructions::PushFalse => Some(&stack::StackBehavior::PushFalseIns),
        avm2_instructions::PushNull => Some(&stack::StackBehavior::PushNullIns),
        avm2_instructions::PushUndefined => Some(&stack::StackBehavior::PushUndefinedIns),
        avm2_instructions::PushNan => Some(&stack::StackBehavior::PushNanIns),
        avm2_instructions::PushNamespace => Some(&stack::StackBehavior::PushNamespaceIns),

        avm2_instructions::Coerce => Some(&types::TypesBehavior::CoerceIns),
        avm2_instructions::CoerceA => Some(&types::TypesBehavior::CoerceAIns),
        avm2_instructions::CoerceO => Some(&types::TypesBehavior::CoerceOIns),
        avm2_instructions::CoerceS => Some(&types::TypesBehavior::CoerceSIns),
        avm2_instructions::ConvertB => Some(&types::TypesBehavior::ConvertBIns),
        avm2_instructions::ConvertD => Some(&types::TypesBehavior::ConvertDIns),
        avm2_instructions::ConvertI => Some(&types::TypesBehavior::ConvertIIns),
        avm2_instructions::ConvertO => Some(&types::TypesBehavior::ConvertOIns),
        avm2_instructions::ConvertS => Some(&types::TypesBehavior::ConvertSIns),
        avm2_instructions::ConvertU => Some(&types::TypesBehavior::ConvertUIns),
        avm2_instructions::AsType => Some(&types::TypesBehavior::AsTypeIns),
        avm2_instructions::AsTypeLate => Some(&types::TypesBehavior::AsTypeLateIns),
        avm2_instructions::IsType => Some(&types::TypesBehavior::IsTypeIns),
        avm2_instructions::IsTypeLate => Some(&types::TypesBehavior::IsTypeLateIns),
        avm2_instructions::InstanceOf => Some(&types::TypesBehavior::InstanceOfIns),
        avm2_instructions::TypeOf => Some(&types::TypesBehavior::TypeOfIns),
        avm2_instructions::ApplyType => Some(&types::TypesBehavior::ApplyTypeIns),

        avm2_instructions::IncLocal => Some(&localregs::LocalregsBehavior::IncLocalIns),
        avm2_instructions::IncLocalI => Some(&localregs::LocalregsBehavior::IncLocalIIns),
        avm2_instructions::DecLocal => Some(&localregs::LocalregsBehavior::DecLocalIns),
        avm2_instructions::DecLocalI => Some(&localregs::LocalregsBehavior::DecLocalIIns),
        avm2_instructions::Kill => Some(&localregs::LocalregsBehavior::KillIns),

        avm2_instructions::GetLocal => Some(&localregs::LocalregsBehavior::GetLocalIns),
        avm2_instructions::GetLocal0 => Some(&localregs::LocalregsBehavior::GetLocal0Ins),
        avm2_instructions::GetLocal1 => Some(&localregs::LocalregsBehavior::GetLocal1Ins),
        avm2_instructions::GetLocal2 => Some(&localregs::LocalregsBehavior::GetLocal2Ins),
        avm2_instructions::GetLocal3 => Some(&localregs::LocalregsBehavior::GetLocal3Ins),
        avm2_instructions::SetLocal => Some(&localregs::LocalregsBehavior::SetLocalIns),
        avm2_instructions::SetLocal0 => Some(&localregs::LocalregsBehavior::SetLocal0Ins),
        avm2_instructions::SetLocal1 => Some(&localregs::LocalregsBehavior::SetLocal1Ins),
        avm2_instructions::SetLocal2 => Some(&localregs::LocalregsBehavior::SetLocal2Ins),
        avm2_instructions::SetLocal3 => Some(&localregs::LocalregsBehavior::SetLocal3Ins),
        _ => dispatch_more::behavior_for_jumps_construction(code),
    }
}
