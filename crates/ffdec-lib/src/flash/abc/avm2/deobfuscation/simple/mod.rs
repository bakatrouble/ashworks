// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of `AVM2DeobfuscatorSimple.java`:
//! constant-branch folding via symbolic
//! re-execution over `LocalDataArea` (EcmaValue
//! domain). Parent of the Registers remover.
//! Java does not call this variant from
//! `AVM2Code.removeTraps` (the Old variant runs
//! there).
//!
//! Documented deviations:
//! - `FixItemCounterStack` is a plain operand
//!   stack (item counters only affect printing;
//!   `ExecutionResult.allItemsFixed` reads as
//!   "no not-compile-time sentinel on the stack").
//! - Java's `NotCompileTime.INSTANCE` identity
//!   checks use the unified `EcmaValue::NotCompileTime`
//!   sentinel (previously the
//!   `"not_compile_time"` string stand-in, whose real
//!   string constants also tripped the guards).
//! - `makePush` reuses existing pool entries only
//!   (Java's pool is mutable); integral numbers
//!   take the Integer push path (the port execute
//!   domain does not distinguish Integer/Double).
//! - `inlineIns` membership is structural
//!   (address + opcode), not Java identity.
//! - `adr2pos` failures break the fold instead of
//!   throwing (Java propagates).

pub mod execute;
pub mod execute_walk;

use crate::flash::abc::avm2::deobfuscation::simple::execute::ExecuteInstructionsArgs;
use std::collections::HashMap;
use std::rc::Rc;

use ash_abc_core::structured::{Abc, MethodBody};

use crate::flash::EcmaValue;
use crate::flash::abc::avm2::avm2_code::Avm2Code;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::avm2_instructions as op;
use crate::flash::abc::avm2::local_data_area::LocalDataArea;

use super::simple_old::local_reserved_count;
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
use crate::flash::abc::avm2::instructions::instruction_set_at;
use crate::flash::ecma::not_compile_time::NotCompileTime;

/// Maximum instructions per execute pass (Java
/// `executionLimit`, AVM2DeobfuscatorSimple.java:97).
pub(crate) const EXECUTION_LIMIT: i32 = 30000;

/// The not-compile-time sentinel value (Java
/// `NotCompileTime.INSTANCE`; see module doc).
pub(crate) fn not_compile_time_value() -> EcmaValue {
    EcmaValue::NotCompileTime(NotCompileTime::instance())
}

/// Whether a value is the not-compile-time sentinel.
pub(crate) fn is_not_compile_time(value: &EcmaValue) -> bool {
    matches!(value, EcmaValue::NotCompileTime(_))
}

/// Execution result snapshot (Java
/// `ExecutionResult`, AVM2DeobfuscatorSimple.java:423-440);
/// populated only when a caller passes one (ported
/// callers pass none, as upstream).
#[derive(Debug, Default)]
pub struct ExecutionResult {
    /// Next index (Java `idx`).
    pub idx: i32,
    /// Instructions processed (Java
    /// `instructionsProcessed`).
    pub instructions_processed: i32,
    /// Operand stack snapshot (Java `stack`).
    pub stack: Vec<EcmaValue>,
}

/// `DeobfuscatePopIns` instruction (Java
/// `DeobfuscatePopIns.getInstance()`; Pop definition
/// renamed, DeobfuscatePopIns.java:37-55).
pub(crate) fn deobfuscate_pop_instruction(address: i64) -> Avm2Instruction {
    let mut definition = instruction_set_at(op::Pop)
        .cloned()
        .unwrap_or_else(|| InstructionDefinition::unknown(op::Pop));
    definition.name = "ffdec_deobfuscatepop";
    Avm2Instruction::new(address, definition, Vec::new())
}

/// Push instruction for a value (Java
/// `AVM2ConstantPool.makePush`, AVM2ConstantPool.java:1304-1334;
/// pool-creation cases return `None` here).
/// Pool vecs carry the dummy at index 0, so
/// `position()` is already the 1-based operand
/// (Java `indexOf` semantics); fixed a
/// stray `+ 1` here.
pub(crate) fn make_push_ecma(abc: &Abc, value: &EcmaValue) -> Option<Avm2Instruction> {
    match value {
        EcmaValue::Undefined => Some(Avm2Instruction::new_with_code(
            0,
            op::PushUndefined,
            Vec::new(),
        )),
        EcmaValue::Null => Some(Avm2Instruction::new_with_code(0, op::PushNull, Vec::new())),
        EcmaValue::Bool(true) => Some(Avm2Instruction::new_with_code(0, op::PushTrue, Vec::new())),
        EcmaValue::Bool(false) => {
            Some(Avm2Instruction::new_with_code(0, op::PushFalse, Vec::new()))
        }
        EcmaValue::Str(text) if !is_not_compile_time(value) => {
            let index = abc
                .pool
                .strings
                .iter()
                .position(|candidate| candidate.as_slice() == text.as_bytes())?;
            Some(Avm2Instruction::new_with_code(
                0,
                op::PushString,
                vec![i32::try_from(index).unwrap_or(i32::MAX)],
            ))
        }
        EcmaValue::Number(number) => {
            if number.fract() == 0.0
                && *number >= f64::from(i32::MIN)
                && *number <= f64::from(i32::MAX)
            {
                #[expect(
                    clippy::cast_possible_truncation,
                    reason = "integral f64 range-checked to i32 above"
                )]
                let value = *number as i32;
                if (-128..=127).contains(&value) {
                    return Some(Avm2Instruction::new_with_code(0, op::PushByte, vec![value]));
                }
                if (-32768..=32767).contains(&value) {
                    return Some(Avm2Instruction::new_with_code(
                        0,
                        op::PushShort,
                        vec![value & 0xffff],
                    ));
                }
                let index = abc
                    .pool
                    .ints
                    .iter()
                    .position(|candidate| *candidate == value)?;
                return Some(Avm2Instruction::new_with_code(
                    0,
                    op::PushInt,
                    vec![i32::try_from(index).unwrap_or(i32::MAX)],
                ));
            }
            let index = abc
                .pool
                .doubles
                .iter()
                .position(|candidate| *candidate == number.to_bits())?;
            Some(Avm2Instruction::new_with_code(
                0,
                op::PushDouble,
                vec![i32::try_from(index).unwrap_or(i32::MAX)],
            ))
        }
        // NotCompileTime sentinel: Java makePush returns null.
        _ => None,
    }
}

/// Whether the opcode is in the Java `ok` list
/// (AVM2DeobfuscatorSimple.java:243-293) or an
/// IfTypeIns; the `isNotCompileTimeSupported` arm
/// is checked at the call site.
pub(crate) fn is_ok_code(code: i32) -> bool {
    use crate::flash::abc::avm2::instructions::if_type_ins::is_if_type;

    is_if_type(code)
        || matches!(
            code,
            op::PushByte
                | op::PushShort
                | op::PushInt
                | op::PushDouble
                | op::PushString
                | op::PushNull
                | op::PushUndefined
                | op::PushFalse
                | op::PushTrue
                | op::Dup
                | op::Swap
                | op::Add
                | op::AddI
                | op::Subtract
                | op::SubtractI
                | op::Modulo
                | op::Multiply
                | op::MultiplyI
                | op::Divide
                | op::BitAnd
                | op::BitXor
                | op::BitOr
                | op::LShift
                | op::RShift
                | op::URShift
                | op::Equals
                | op::Not
                | op::Negate
                | op::NegateI
                | op::Increment
                | op::IncrementI
                | op::Decrement
                | op::DecrementI
                | op::LessEquals
                | op::GreaterEquals
                | op::GreaterThan
                | op::LessThan
                | op::StrictEquals
                | op::Pop
                | op::GetLocal
                | op::GetLocal0
                | op::GetLocal1
                | op::GetLocal2
                | op::GetLocal3
                | op::SetLocal
                | op::SetLocal0
                | op::SetLocal1
                | op::SetLocal2
                | op::SetLocal3
                | op::NewFunction
                | op::NewArray
                | op::NewObject
                | op::GetProperty
                | op::Coerce
                | op::CoerceA
                | op::CoerceB
                | op::CoerceD
                | op::CoerceI
                | op::CoerceO
                | op::CoerceS
                | op::CoerceU
                | op::ConvertB
                | op::ConvertD
                | op::ConvertF
                | op::ConvertI
                | op::ConvertO
                | op::ConvertS
                | op::ConvertU
        )
}

/// Initializes local registers (Java
/// `initLocalRegs`, AVM2DeobfuscatorSimple.java:163-170).
pub(crate) fn init_local_regs(
    local_data: &mut LocalDataArea,
    local_reserved_count: i32,
    max_regs: i32,
    execute_from_first: bool,
) {
    for reg in 0..local_reserved_count {
        local_data
            .local_registers
            .insert(reg, not_compile_time_value());
    }
    for reg in local_reserved_count..max_regs {
        let value = if execute_from_first {
            EcmaValue::Undefined
        } else {
            not_compile_time_value()
        };
        local_data.local_registers.insert(reg, value);
    }
}

/// Removes obfuscation ifs (Java
/// `removeObfuscationIfs`,
/// AVM2DeobfuscatorSimple.java:118-153; upstream
/// always returns `false`).
pub fn remove_obfuscation_ifs(
    code: &mut Avm2Code,
    body: &mut MethodBody,
    abc: &Rc<Abc>,
    inline_ins: Option<&Avm2Instruction>,
) -> bool {
    if code.code.is_empty() {
        return false;
    }
    let mut static_regs: HashMap<i32, EcmaValue> = HashMap::new();
    if let Some(inline) = inline_ins
        && super::simple_old::is_get_local(inline.definition.code)
    {
        let reg = super::simple_old::register_id(inline);
        static_regs.insert(reg, EcmaValue::Undefined);
    }
    if code.code.is_empty() {
        return false;
    }
    let mut local_data = LocalDataArea::new();
    let local_reserved = local_reserved_count(abc, body);
    let max_regs = i32::try_from(body.max_locals).unwrap_or(i32::MAX);
    let mut i: i32 = 0;
    while i < i32::try_from(code.code.len()).unwrap_or(i32::MAX) {
        local_data.clear();
        init_local_regs(&mut local_data, local_reserved, max_regs, i == 0);
        let end = i32::try_from(code.code.len()).unwrap_or(i32::MAX) - 1;
        if execute::execute_instructions(ExecuteInstructionsArgs {
            static_regs: &mut static_regs,
            code,
            body,
            abc,
            local_data: &mut local_data,
            start_idx: i,
            end_idx: end,
            result: None,
            inline_ins,
        }) {
            code.remove_dead_code(body);
            i -= 1;
        }
        i += 1;
    }
    false
}

/// Trap removal entry (Java `avm2CodeRemoveTraps`,
/// AVM2DeobfuscatorSimple.java:412-418).
pub fn avm2_code_remove_traps(
    code: &mut Avm2Code,
    body: &mut MethodBody,
    abc: &Rc<Abc>,
    _script_index: i32,
    _class_index: i32,
    _is_static: bool,
) {
    code.remove_dead_code(body);
    remove_obfuscation_ifs(code, body, abc, None);
    super::zero_jumps_null_pushes::remove_zero_jumps(code, body);
    super::zero_jumps_null_pushes::remove_null_pushes(code, body);
}
