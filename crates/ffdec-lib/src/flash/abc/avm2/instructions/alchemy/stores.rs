// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped InsBehavior bodies: Si8, Si16, Si32, Sf32, Sf64 (pilot).
//! Ported verbatim from the per-Java-class modules (citations below);
//! `instruction_set_at` is reached by an absolute crate path.

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
use crate::flash::abc::avm2::exceptions::avm2_range_error_exception::Avm2RangeErrorException;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::ins_behavior::{InsTranslateCtx, pop_operand};
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
use crate::flash::abc::avm2::local_data_area::LocalDataArea;
use crate::flash::abc::avm2::model::alchemy_store_avm2_item::AlchemyStoreAvm2Item;

/// `Si8` bodies (Java `com.jpexs.decompiler.flash.abc.avm2.instructions.alchemy.Si8Ins.java`).
/// Si8Ins instruction behavior (Java `Si8Ins`).
pub(super) fn stores_si8_translate(ctx: &mut InsTranslateCtx) {
    let (ofs, _ofs_ir) = ctx.pop_entry_required();
    let (value, _value_ir) = ctx.pop_entry_required();
    ctx.stack.add_to_output(Box::new(AlchemyStoreAvm2Item::new(
        Some(ctx.ins_rc()),
        ctx.line_start_instruction.clone(),
        crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(value)),
        crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(ofs)),
        "i".to_string(),
        8,
    )));
}

pub(super) fn stores_si8_execute(
    lda: &mut LocalDataArea,
    _constants: &Avm2ConstantPool,
    _ins: &Avm2Instruction,
) -> Result<bool, Avm2ExecutionException> {
    let addr = pop_operand(lda).to_int32();
    let domain_memory = lda.get_domain_memory();
    if addr < 0 || usize::try_from(addr).unwrap_or(usize::MAX) >= domain_memory.len() {
        return Err(Avm2RangeErrorException::new(1506, lda.is_debug()).to_execution_exception());
    }
    // Upstream discards the value (todo: set domain
    // memory); the conversion pop is preserved.
    let _value = pop_operand(lda).to_int32();
    Ok(true)
}

pub(super) fn stores_si8_stack_pop_count(
    _ins: &Avm2Instruction,
    _abc: Option<&ash_abc_core::structured::Abc>,
) -> i32 {
    2
}

/// Definition for `Si8` (Java constructor super call).
pub(super) fn stores_si8_definition() -> InstructionDefinition {
    crate::flash::abc::avm2::instructions::instruction_set_at(
        crate::flash::abc::avm2::instructions::avm2_instructions::Si8,
    )
    .cloned()
    .unwrap_or_else(|| {
        InstructionDefinition::unknown(
            crate::flash::abc::avm2::instructions::avm2_instructions::Si8,
        )
    })
}

/// `Si16` bodies (Java `com.jpexs.decompiler.flash.abc.avm2.instructions.alchemy.Si16Ins.java`).
/// Si16Ins instruction behavior (Java `Si16Ins`).
pub(super) fn stores_si16_translate(ctx: &mut InsTranslateCtx) {
    let (ofs, _ofs_ir) = ctx.pop_entry_required();
    let (value, _value_ir) = ctx.pop_entry_required();
    ctx.stack.add_to_output(Box::new(AlchemyStoreAvm2Item::new(
        Some(ctx.ins_rc()),
        ctx.line_start_instruction.clone(),
        crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(value)),
        crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(ofs)),
        "i".to_string(),
        16,
    )));
}

pub(super) fn stores_si16_execute(
    lda: &mut LocalDataArea,
    _constants: &Avm2ConstantPool,
    _ins: &Avm2Instruction,
) -> Result<bool, Avm2ExecutionException> {
    let addr = pop_operand(lda).to_int32();
    let domain_memory = lda.get_domain_memory();
    if addr < 0 || usize::try_from(addr).unwrap_or(usize::MAX) >= domain_memory.len() {
        return Err(Avm2RangeErrorException::new(1506, lda.is_debug()).to_execution_exception());
    }
    // Upstream discards the value (todo: set domain
    // memory); the conversion pop is preserved.
    let _value = pop_operand(lda).to_int32();
    Ok(true)
}

pub(super) fn stores_si16_stack_pop_count(
    _ins: &Avm2Instruction,
    _abc: Option<&ash_abc_core::structured::Abc>,
) -> i32 {
    2
}

/// Definition for `Si16` (Java constructor super call).
pub(super) fn stores_si16_definition() -> InstructionDefinition {
    crate::flash::abc::avm2::instructions::instruction_set_at(
        crate::flash::abc::avm2::instructions::avm2_instructions::Si16,
    )
    .cloned()
    .unwrap_or_else(|| {
        InstructionDefinition::unknown(
            crate::flash::abc::avm2::instructions::avm2_instructions::Si16,
        )
    })
}

/// `Si32` bodies (Java `com.jpexs.decompiler.flash.abc.avm2.instructions.alchemy.Si32Ins.java`).
/// Si32Ins instruction behavior (Java `Si32Ins`).
pub(super) fn stores_si32_translate(ctx: &mut InsTranslateCtx) {
    let (ofs, _ofs_ir) = ctx.pop_entry_required();
    let (value, _value_ir) = ctx.pop_entry_required();
    ctx.stack.add_to_output(Box::new(AlchemyStoreAvm2Item::new(
        Some(ctx.ins_rc()),
        ctx.line_start_instruction.clone(),
        crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(value)),
        crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(ofs)),
        "i".to_string(),
        32,
    )));
}

pub(super) fn stores_si32_execute(
    lda: &mut LocalDataArea,
    _constants: &Avm2ConstantPool,
    _ins: &Avm2Instruction,
) -> Result<bool, Avm2ExecutionException> {
    let addr = pop_operand(lda).to_int32();
    let domain_memory = lda.get_domain_memory();
    if addr < 0 || usize::try_from(addr).unwrap_or(usize::MAX) >= domain_memory.len() {
        return Err(Avm2RangeErrorException::new(1506, lda.is_debug()).to_execution_exception());
    }
    // Upstream discards the value (todo: set domain
    // memory); the conversion pop is preserved.
    let _value = pop_operand(lda).to_int32();
    Ok(true)
}

pub(super) fn stores_si32_stack_pop_count(
    _ins: &Avm2Instruction,
    _abc: Option<&ash_abc_core::structured::Abc>,
) -> i32 {
    2
}

/// Definition for `Si32` (Java constructor super call).
pub(super) fn stores_si32_definition() -> InstructionDefinition {
    crate::flash::abc::avm2::instructions::instruction_set_at(
        crate::flash::abc::avm2::instructions::avm2_instructions::Si32,
    )
    .cloned()
    .unwrap_or_else(|| {
        InstructionDefinition::unknown(
            crate::flash::abc::avm2::instructions::avm2_instructions::Si32,
        )
    })
}

/// `Sf32` bodies (Java `com.jpexs.decompiler.flash.abc.avm2.instructions.alchemy.Sf32Ins.java`).
/// Sf32Ins instruction behavior (Java `Sf32Ins`).
pub(super) fn stores_sf32_translate(ctx: &mut InsTranslateCtx) {
    let (ofs, _ofs_ir) = ctx.pop_entry_required();
    let (value, _value_ir) = ctx.pop_entry_required();
    ctx.stack.add_to_output(Box::new(AlchemyStoreAvm2Item::new(
        Some(ctx.ins_rc()),
        ctx.line_start_instruction.clone(),
        crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(value)),
        crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(ofs)),
        "f".to_string(),
        32,
    )));
}

pub(super) fn stores_sf32_execute(
    lda: &mut LocalDataArea,
    _constants: &Avm2ConstantPool,
    _ins: &Avm2Instruction,
) -> Result<bool, Avm2ExecutionException> {
    let addr = pop_operand(lda).to_int32();
    let domain_memory = lda.get_domain_memory();
    if addr < 0 || usize::try_from(addr).unwrap_or(usize::MAX) >= domain_memory.len() {
        return Err(Avm2RangeErrorException::new(1506, lda.is_debug()).to_execution_exception());
    }
    // Upstream discards the value (todo: set domain
    // memory); the conversion pop is preserved.
    let _value = pop_operand(lda).to_number();
    Ok(true)
}

pub(super) fn stores_sf32_stack_pop_count(
    _ins: &Avm2Instruction,
    _abc: Option<&ash_abc_core::structured::Abc>,
) -> i32 {
    2
}

/// Definition for `Sf32` (Java constructor super call).
pub(super) fn stores_sf32_definition() -> InstructionDefinition {
    crate::flash::abc::avm2::instructions::instruction_set_at(
        crate::flash::abc::avm2::instructions::avm2_instructions::Sf32,
    )
    .cloned()
    .unwrap_or_else(|| {
        InstructionDefinition::unknown(
            crate::flash::abc::avm2::instructions::avm2_instructions::Sf32,
        )
    })
}

/// `Sf64` bodies (Java `com.jpexs.decompiler.flash.abc.avm2.instructions.alchemy.Sf64Ins.java`).
/// Sf64Ins instruction behavior (Java `Sf64Ins`).
pub(super) fn stores_sf64_translate(ctx: &mut InsTranslateCtx) {
    let (ofs, _ofs_ir) = ctx.pop_entry_required();
    let (value, _value_ir) = ctx.pop_entry_required();
    ctx.stack.add_to_output(Box::new(AlchemyStoreAvm2Item::new(
        Some(ctx.ins_rc()),
        ctx.line_start_instruction.clone(),
        crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(value)),
        crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(ofs)),
        "f".to_string(),
        64,
    )));
}

pub(super) fn stores_sf64_execute(
    lda: &mut LocalDataArea,
    _constants: &Avm2ConstantPool,
    _ins: &Avm2Instruction,
) -> Result<bool, Avm2ExecutionException> {
    let addr = pop_operand(lda).to_int32();
    let domain_memory = lda.get_domain_memory();
    if addr < 0 || usize::try_from(addr).unwrap_or(usize::MAX) >= domain_memory.len() {
        return Err(Avm2RangeErrorException::new(1506, lda.is_debug()).to_execution_exception());
    }
    // Upstream discards the value (todo: set domain
    // memory); the conversion pop is preserved.
    let _value = pop_operand(lda).to_number();
    Ok(true)
}

pub(super) fn stores_sf64_stack_pop_count(
    _ins: &Avm2Instruction,
    _abc: Option<&ash_abc_core::structured::Abc>,
) -> i32 {
    2
}

/// Definition for `Sf64` (Java constructor super call).
pub(super) fn stores_sf64_definition() -> InstructionDefinition {
    crate::flash::abc::avm2::instructions::instruction_set_at(
        crate::flash::abc::avm2::instructions::avm2_instructions::Sf64,
    )
    .cloned()
    .unwrap_or_else(|| {
        InstructionDefinition::unknown(
            crate::flash::abc::avm2::instructions::avm2_instructions::Sf64,
        )
    })
}
