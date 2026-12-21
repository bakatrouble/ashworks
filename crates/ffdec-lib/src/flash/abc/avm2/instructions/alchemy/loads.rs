// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped InsBehavior bodies: Li8, Li16, Li32, Lf32, Lf64 (pilot).
//! Ported verbatim from the per-Java-class modules (citations below);
//! `instruction_set_at` is reached by an absolute crate path.

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
use crate::flash::abc::avm2::exceptions::avm2_range_error_exception::Avm2RangeErrorException;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::ins_behavior::{InsTranslateCtx, pop_operand};
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
use crate::flash::abc::avm2::local_data_area::LocalDataArea;
use crate::flash::abc::avm2::model::alchemy_load_avm2_item::AlchemyLoadAvm2Item;

/// `Li8` bodies (Java `com.jpexs.decompiler.flash.abc.avm2.instructions.alchemy.Li8Ins.java`).
/// Li8Ins instruction behavior (Java `Li8Ins`).
pub(super) fn loads_li8_translate(ctx: &mut InsTranslateCtx) {
    let (ofs, _ofs_ir) = ctx.pop_entry_required();
    ctx.stack.push_auto(
        crate::graph::item_arena::alloc_current(Box::new(AlchemyLoadAvm2Item::new(
            Some(ctx.ins_rc()),
            ctx.line_start_instruction.clone(),
            crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(ofs)),
            "i".to_string(),
            8,
        ))),
        ctx.local_data,
        crate::ir::Dialect::As3,
    );
}

#[expect(
    clippy::cast_possible_wrap,
    reason = "Java domain-memory byte is signed; widening to double matches upstream"
)]
pub(super) fn loads_li8_execute(
    lda: &mut LocalDataArea,
    _constants: &Avm2ConstantPool,
    _ins: &Avm2Instruction,
) -> Result<bool, Avm2ExecutionException> {
    let addr = pop_operand(lda).to_int32();
    let domain_memory = lda.get_domain_memory();
    if addr < 0 || usize::try_from(addr).unwrap_or(usize::MAX) >= domain_memory.len() {
        return Err(Avm2RangeErrorException::new(1506, lda.is_debug()).to_execution_exception());
    }
    // Upstream reads a single (signed Java) byte as
    // double for every load width (todo upstream).
    let byte = i32::from(domain_memory[usize::try_from(addr).unwrap_or(0)] as i8);
    lda.operand_stack
        .push(crate::flash::EcmaValue::Number(f64::from(byte)));
    Ok(true)
}

pub(super) fn loads_li8_stack_pop_count(
    _ins: &Avm2Instruction,
    _abc: Option<&ash_abc_core::structured::Abc>,
) -> i32 {
    1
}

pub(super) fn loads_li8_stack_push_count(
    _ins: &Avm2Instruction,
    _abc: Option<&ash_abc_core::structured::Abc>,
) -> i32 {
    1
}

/// Definition for `Li8` (Java constructor super call).
pub(super) fn loads_li8_definition() -> InstructionDefinition {
    crate::flash::abc::avm2::instructions::instruction_set_at(
        crate::flash::abc::avm2::instructions::avm2_instructions::Li8,
    )
    .cloned()
    .unwrap_or_else(|| {
        InstructionDefinition::unknown(
            crate::flash::abc::avm2::instructions::avm2_instructions::Li8,
        )
    })
}

/// `Li16` bodies (Java `com.jpexs.decompiler.flash.abc.avm2.instructions.alchemy.Li16Ins.java`).
/// Li16Ins instruction behavior (Java `Li16Ins`).
pub(super) fn loads_li16_translate(ctx: &mut InsTranslateCtx) {
    let (ofs, _ofs_ir) = ctx.pop_entry_required();
    ctx.stack.push_auto(
        crate::graph::item_arena::alloc_current(Box::new(AlchemyLoadAvm2Item::new(
            Some(ctx.ins_rc()),
            ctx.line_start_instruction.clone(),
            crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(ofs)),
            "i".to_string(),
            16,
        ))),
        ctx.local_data,
        crate::ir::Dialect::As3,
    );
}

#[expect(
    clippy::cast_possible_wrap,
    reason = "Java domain-memory byte is signed; widening to double matches upstream"
)]
pub(super) fn loads_li16_execute(
    lda: &mut LocalDataArea,
    _constants: &Avm2ConstantPool,
    _ins: &Avm2Instruction,
) -> Result<bool, Avm2ExecutionException> {
    let addr = pop_operand(lda).to_int32();
    let domain_memory = lda.get_domain_memory();
    if addr < 0 || usize::try_from(addr).unwrap_or(usize::MAX) >= domain_memory.len() {
        return Err(Avm2RangeErrorException::new(1506, lda.is_debug()).to_execution_exception());
    }
    // Upstream reads a single (signed Java) byte as
    // double for every load width (todo upstream).
    let byte = i32::from(domain_memory[usize::try_from(addr).unwrap_or(0)] as i8);
    lda.operand_stack
        .push(crate::flash::EcmaValue::Number(f64::from(byte)));
    Ok(true)
}

pub(super) fn loads_li16_stack_pop_count(
    _ins: &Avm2Instruction,
    _abc: Option<&ash_abc_core::structured::Abc>,
) -> i32 {
    1
}

pub(super) fn loads_li16_stack_push_count(
    _ins: &Avm2Instruction,
    _abc: Option<&ash_abc_core::structured::Abc>,
) -> i32 {
    1
}

/// Definition for `Li16` (Java constructor super call).
pub(super) fn loads_li16_definition() -> InstructionDefinition {
    crate::flash::abc::avm2::instructions::instruction_set_at(
        crate::flash::abc::avm2::instructions::avm2_instructions::Li16,
    )
    .cloned()
    .unwrap_or_else(|| {
        InstructionDefinition::unknown(
            crate::flash::abc::avm2::instructions::avm2_instructions::Li16,
        )
    })
}

/// `Li32` bodies (Java `com.jpexs.decompiler.flash.abc.avm2.instructions.alchemy.Li32Ins.java`).
/// Li32Ins instruction behavior (Java `Li32Ins`).
pub(super) fn loads_li32_translate(ctx: &mut InsTranslateCtx) {
    let (ofs, _ofs_ir) = ctx.pop_entry_required();
    ctx.stack.push_auto(
        crate::graph::item_arena::alloc_current(Box::new(AlchemyLoadAvm2Item::new(
            Some(ctx.ins_rc()),
            ctx.line_start_instruction.clone(),
            crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(ofs)),
            "i".to_string(),
            32,
        ))),
        ctx.local_data,
        crate::ir::Dialect::As3,
    );
}

#[expect(
    clippy::cast_possible_wrap,
    reason = "Java domain-memory byte is signed; widening to double matches upstream"
)]
pub(super) fn loads_li32_execute(
    lda: &mut LocalDataArea,
    _constants: &Avm2ConstantPool,
    _ins: &Avm2Instruction,
) -> Result<bool, Avm2ExecutionException> {
    let addr = pop_operand(lda).to_int32();
    let domain_memory = lda.get_domain_memory();
    if addr < 0 || usize::try_from(addr).unwrap_or(usize::MAX) >= domain_memory.len() {
        return Err(Avm2RangeErrorException::new(1506, lda.is_debug()).to_execution_exception());
    }
    // Upstream reads a single (signed Java) byte as
    // double for every load width (todo upstream).
    let byte = i32::from(domain_memory[usize::try_from(addr).unwrap_or(0)] as i8);
    lda.operand_stack
        .push(crate::flash::EcmaValue::Number(f64::from(byte)));
    Ok(true)
}

pub(super) fn loads_li32_stack_pop_count(
    _ins: &Avm2Instruction,
    _abc: Option<&ash_abc_core::structured::Abc>,
) -> i32 {
    1
}

pub(super) fn loads_li32_stack_push_count(
    _ins: &Avm2Instruction,
    _abc: Option<&ash_abc_core::structured::Abc>,
) -> i32 {
    1
}

/// Definition for `Li32` (Java constructor super call).
pub(super) fn loads_li32_definition() -> InstructionDefinition {
    crate::flash::abc::avm2::instructions::instruction_set_at(
        crate::flash::abc::avm2::instructions::avm2_instructions::Li32,
    )
    .cloned()
    .unwrap_or_else(|| {
        InstructionDefinition::unknown(
            crate::flash::abc::avm2::instructions::avm2_instructions::Li32,
        )
    })
}

/// `Lf32` bodies (Java `com.jpexs.decompiler.flash.abc.avm2.instructions.alchemy.Lf32Ins.java`).
/// Lf32Ins instruction behavior (Java `Lf32Ins`).
pub(super) fn loads_lf32_translate(ctx: &mut InsTranslateCtx) {
    let (ofs, _ofs_ir) = ctx.pop_entry_required();
    ctx.stack.push_auto(
        crate::graph::item_arena::alloc_current(Box::new(AlchemyLoadAvm2Item::new(
            Some(ctx.ins_rc()),
            ctx.line_start_instruction.clone(),
            crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(ofs)),
            "f".to_string(),
            32,
        ))),
        ctx.local_data,
        crate::ir::Dialect::As3,
    );
}

#[expect(
    clippy::cast_possible_wrap,
    reason = "Java domain-memory byte is signed; widening to double matches upstream"
)]
pub(super) fn loads_lf32_execute(
    lda: &mut LocalDataArea,
    _constants: &Avm2ConstantPool,
    _ins: &Avm2Instruction,
) -> Result<bool, Avm2ExecutionException> {
    let addr = pop_operand(lda).to_int32();
    let domain_memory = lda.get_domain_memory();
    if addr < 0 || usize::try_from(addr).unwrap_or(usize::MAX) >= domain_memory.len() {
        return Err(Avm2RangeErrorException::new(1506, lda.is_debug()).to_execution_exception());
    }
    // Upstream reads a single (signed Java) byte as
    // double for every load width (todo upstream).
    let byte = i32::from(domain_memory[usize::try_from(addr).unwrap_or(0)] as i8);
    lda.operand_stack
        .push(crate::flash::EcmaValue::Number(f64::from(byte)));
    Ok(true)
}

pub(super) fn loads_lf32_stack_pop_count(
    _ins: &Avm2Instruction,
    _abc: Option<&ash_abc_core::structured::Abc>,
) -> i32 {
    1
}

pub(super) fn loads_lf32_stack_push_count(
    _ins: &Avm2Instruction,
    _abc: Option<&ash_abc_core::structured::Abc>,
) -> i32 {
    1
}

/// Definition for `Lf32` (Java constructor super call).
pub(super) fn loads_lf32_definition() -> InstructionDefinition {
    crate::flash::abc::avm2::instructions::instruction_set_at(
        crate::flash::abc::avm2::instructions::avm2_instructions::Lf32,
    )
    .cloned()
    .unwrap_or_else(|| {
        InstructionDefinition::unknown(
            crate::flash::abc::avm2::instructions::avm2_instructions::Lf32,
        )
    })
}

/// `Lf64` bodies (Java `com.jpexs.decompiler.flash.abc.avm2.instructions.alchemy.Lf64Ins.java`).
/// Lf64Ins instruction behavior (Java `Lf64Ins`).
pub(super) fn loads_lf64_translate(ctx: &mut InsTranslateCtx) {
    let (ofs, _ofs_ir) = ctx.pop_entry_required();
    ctx.stack.push_auto(
        crate::graph::item_arena::alloc_current(Box::new(AlchemyLoadAvm2Item::new(
            Some(ctx.ins_rc()),
            ctx.line_start_instruction.clone(),
            crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(ofs)),
            "f".to_string(),
            64,
        ))),
        ctx.local_data,
        crate::ir::Dialect::As3,
    );
}

#[expect(
    clippy::cast_possible_wrap,
    reason = "Java domain-memory byte is signed; widening to double matches upstream"
)]
pub(super) fn loads_lf64_execute(
    lda: &mut LocalDataArea,
    _constants: &Avm2ConstantPool,
    _ins: &Avm2Instruction,
) -> Result<bool, Avm2ExecutionException> {
    let addr = pop_operand(lda).to_int32();
    let domain_memory = lda.get_domain_memory();
    if addr < 0 || usize::try_from(addr).unwrap_or(usize::MAX) >= domain_memory.len() {
        return Err(Avm2RangeErrorException::new(1506, lda.is_debug()).to_execution_exception());
    }
    // Upstream reads a single (signed Java) byte as
    // double for every load width (todo upstream).
    let byte = i32::from(domain_memory[usize::try_from(addr).unwrap_or(0)] as i8);
    lda.operand_stack
        .push(crate::flash::EcmaValue::Number(f64::from(byte)));
    Ok(true)
}

pub(super) fn loads_lf64_stack_pop_count(
    _ins: &Avm2Instruction,
    _abc: Option<&ash_abc_core::structured::Abc>,
) -> i32 {
    1
}

pub(super) fn loads_lf64_stack_push_count(
    _ins: &Avm2Instruction,
    _abc: Option<&ash_abc_core::structured::Abc>,
) -> i32 {
    1
}

/// Definition for `Lf64` (Java constructor super call).
pub(super) fn loads_lf64_definition() -> InstructionDefinition {
    crate::flash::abc::avm2::instructions::instruction_set_at(
        crate::flash::abc::avm2::instructions::avm2_instructions::Lf64,
    )
    .cloned()
    .unwrap_or_else(|| {
        InstructionDefinition::unknown(
            crate::flash::abc::avm2::instructions::avm2_instructions::Lf64,
        )
    })
}
