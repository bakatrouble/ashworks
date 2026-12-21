// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped InsBehavior bodies: Sxi1, Sxi8, Sxi16 (pilot).
//! Ported verbatim from the per-Java-class modules (citations below);
//! `instruction_set_at` is reached by an absolute crate path.

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::ins_behavior::{InsTranslateCtx, pop_operand};
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
use crate::flash::abc::avm2::local_data_area::LocalDataArea;
use crate::flash::abc::avm2::model::alchemy_sign_extend_avm2_item::AlchemySignExtendAvm2Item;

/// `Sxi1` bodies (Java `com.jpexs.decompiler.flash.abc.avm2.instructions.alchemy.Sxi1Ins.java`).
/// Sxi1Ins instruction behavior (Java `Sxi1Ins`).
pub(super) fn sign_extend_sxi1_translate(ctx: &mut InsTranslateCtx) {
    let (value, _value_ir) = ctx.pop_entry_required();
    ctx.stack.push_auto(
        crate::graph::item_arena::alloc_current(Box::new(AlchemySignExtendAvm2Item::new(
            Some(ctx.ins_rc()),
            ctx.line_start_instruction.clone(),
            crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(value)),
            1,
        ))),
        ctx.local_data,
        crate::ir::Dialect::As3,
    );
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "ports InsBehavior::execute signature"
)]
pub(super) fn sign_extend_sxi1_execute(
    lda: &mut LocalDataArea,
    _constants: &Avm2ConstantPool,
    _ins: &Avm2Instruction,
) -> Result<bool, Avm2ExecutionException> {
    let value = -(pop_operand(lda).to_int32() & 0x1);
    lda.operand_stack
        .push(crate::flash::EcmaValue::Number(f64::from(value)));
    Ok(true)
}

pub(super) fn sign_extend_sxi1_stack_pop_count(
    _ins: &Avm2Instruction,
    _abc: Option<&ash_abc_core::structured::Abc>,
) -> i32 {
    1
}

pub(super) fn sign_extend_sxi1_stack_push_count(
    _ins: &Avm2Instruction,
    _abc: Option<&ash_abc_core::structured::Abc>,
) -> i32 {
    1
}

/// Definition for `Sxi1` (Java constructor super call).
pub(super) fn sign_extend_sxi1_definition() -> InstructionDefinition {
    crate::flash::abc::avm2::instructions::instruction_set_at(
        crate::flash::abc::avm2::instructions::avm2_instructions::Sxi1,
    )
    .cloned()
    .unwrap_or_else(|| {
        InstructionDefinition::unknown(
            crate::flash::abc::avm2::instructions::avm2_instructions::Sxi1,
        )
    })
}

/// `Sxi8` bodies (Java `com.jpexs.decompiler.flash.abc.avm2.instructions.alchemy.Sxi8Ins.java`).
/// Sxi8Ins instruction behavior (Java `Sxi8Ins`).
pub(super) fn sign_extend_sxi8_translate(ctx: &mut InsTranslateCtx) {
    let (value, _value_ir) = ctx.pop_entry_required();
    ctx.stack.push_auto(
        crate::graph::item_arena::alloc_current(Box::new(AlchemySignExtendAvm2Item::new(
            Some(ctx.ins_rc()),
            ctx.line_start_instruction.clone(),
            crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(value)),
            8,
        ))),
        ctx.local_data,
        crate::ir::Dialect::As3,
    );
}

#[expect(
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    reason = "Java (byte)/(short) narrowing sign-extends exactly as upstream"
)]
#[expect(
    clippy::unnecessary_wraps,
    reason = "ports InsBehavior::execute signature"
)]
pub(super) fn sign_extend_sxi8_execute(
    lda: &mut LocalDataArea,
    _constants: &Avm2ConstantPool,
    _ins: &Avm2Instruction,
) -> Result<bool, Avm2ExecutionException> {
    let value = i32::from((pop_operand(lda).to_int32() & 0xff) as u8 as i8);
    lda.operand_stack
        .push(crate::flash::EcmaValue::Number(f64::from(value)));
    Ok(true)
}

pub(super) fn sign_extend_sxi8_stack_pop_count(
    _ins: &Avm2Instruction,
    _abc: Option<&ash_abc_core::structured::Abc>,
) -> i32 {
    1
}

pub(super) fn sign_extend_sxi8_stack_push_count(
    _ins: &Avm2Instruction,
    _abc: Option<&ash_abc_core::structured::Abc>,
) -> i32 {
    1
}

/// Definition for `Sxi8` (Java constructor super call).
pub(super) fn sign_extend_sxi8_definition() -> InstructionDefinition {
    crate::flash::abc::avm2::instructions::instruction_set_at(
        crate::flash::abc::avm2::instructions::avm2_instructions::Sxi8,
    )
    .cloned()
    .unwrap_or_else(|| {
        InstructionDefinition::unknown(
            crate::flash::abc::avm2::instructions::avm2_instructions::Sxi8,
        )
    })
}

/// `Sxi16` bodies (Java `com.jpexs.decompiler.flash.abc.avm2.instructions.alchemy.Sxi16Ins.java`).
/// Sxi16Ins instruction behavior (Java `Sxi16Ins`).
pub(super) fn sign_extend_sxi16_translate(ctx: &mut InsTranslateCtx) {
    let (value, _value_ir) = ctx.pop_entry_required();
    ctx.stack.push_auto(
        crate::graph::item_arena::alloc_current(Box::new(AlchemySignExtendAvm2Item::new(
            Some(ctx.ins_rc()),
            ctx.line_start_instruction.clone(),
            crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(value)),
            16,
        ))),
        ctx.local_data,
        crate::ir::Dialect::As3,
    );
}

#[expect(
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    reason = "Java (short) narrowing sign-extends exactly as upstream"
)]
#[expect(
    clippy::unnecessary_wraps,
    reason = "ports InsBehavior::execute signature"
)]
pub(super) fn sign_extend_sxi16_execute(
    lda: &mut LocalDataArea,
    _constants: &Avm2ConstantPool,
    _ins: &Avm2Instruction,
) -> Result<bool, Avm2ExecutionException> {
    let value = i32::from((pop_operand(lda).to_int32() & 0xffff) as u16 as i16);
    lda.operand_stack
        .push(crate::flash::EcmaValue::Number(f64::from(value)));
    Ok(true)
}

pub(super) fn sign_extend_sxi16_stack_pop_count(
    _ins: &Avm2Instruction,
    _abc: Option<&ash_abc_core::structured::Abc>,
) -> i32 {
    1
}

pub(super) fn sign_extend_sxi16_stack_push_count(
    _ins: &Avm2Instruction,
    _abc: Option<&ash_abc_core::structured::Abc>,
) -> i32 {
    1
}

/// Definition for `Sxi16` (Java constructor super call).
pub(super) fn sign_extend_sxi16_definition() -> InstructionDefinition {
    crate::flash::abc::avm2::instructions::instruction_set_at(
        crate::flash::abc::avm2::instructions::avm2_instructions::Sxi16,
    )
    .cloned()
    .unwrap_or_else(|| {
        InstructionDefinition::unknown(
            crate::flash::abc::avm2::instructions::avm2_instructions::Sxi16,
        )
    })
}
