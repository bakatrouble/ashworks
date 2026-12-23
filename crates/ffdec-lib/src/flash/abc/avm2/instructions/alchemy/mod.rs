// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped per-opcode alchemy behaviors (pilot).
//!
//! One enum replaces 13 per-Java-class structs/modules. Bodies live in
//! `loads`/`stores`/`sign_extend` grouped modules (<400 lines each) and
//! dispatch by match on the opcode variant; `jumps_construction_dispatch` returns
//! `&AlchemyBehavior::<Variant>` (promoted to `&'static dyn InsBehavior`).
//!
//! Ported Java classes:
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.alchemy.`
//! `{Li8,Li16,Li32,Lf32,Lf64,Si8,Si16,Si32,Sf32,Sf64,Sxi1,Sxi8,Sxi16}Ins.java`.

mod loads;
mod sign_extend;
mod stores;

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
use crate::flash::abc::avm2::local_data_area::LocalDataArea;

use super::alchemy_type_ins::AlchemyTypeIns;
use super::ins_behavior::{InsBehavior, InsTranslateCtx};

use ash_abc_core::structured::Abc;

use self::loads::{
    loads_lf32_definition, loads_lf32_execute, loads_lf32_stack_pop_count,
    loads_lf32_stack_push_count, loads_lf32_translate, loads_lf64_definition, loads_lf64_execute,
    loads_lf64_stack_pop_count, loads_lf64_stack_push_count, loads_lf64_translate,
    loads_li8_definition, loads_li8_execute, loads_li8_stack_pop_count, loads_li8_stack_push_count,
    loads_li8_translate, loads_li16_definition, loads_li16_execute, loads_li16_stack_pop_count,
    loads_li16_stack_push_count, loads_li16_translate, loads_li32_definition, loads_li32_execute,
    loads_li32_stack_pop_count, loads_li32_stack_push_count, loads_li32_translate,
};
use self::sign_extend::{
    sign_extend_sxi1_definition, sign_extend_sxi1_execute, sign_extend_sxi1_stack_pop_count,
    sign_extend_sxi1_stack_push_count, sign_extend_sxi1_translate, sign_extend_sxi8_definition,
    sign_extend_sxi8_execute, sign_extend_sxi8_stack_pop_count, sign_extend_sxi8_stack_push_count,
    sign_extend_sxi8_translate, sign_extend_sxi16_definition, sign_extend_sxi16_execute,
    sign_extend_sxi16_stack_pop_count, sign_extend_sxi16_stack_push_count,
    sign_extend_sxi16_translate,
};
use self::stores::{
    stores_sf32_definition, stores_sf32_execute, stores_sf32_stack_pop_count,
    stores_sf32_translate, stores_sf64_definition, stores_sf64_execute,
    stores_sf64_stack_pop_count, stores_sf64_translate, stores_si8_definition, stores_si8_execute,
    stores_si8_stack_pop_count, stores_si8_translate, stores_si16_definition, stores_si16_execute,
    stores_si16_stack_pop_count, stores_si16_translate, stores_si32_definition,
    stores_si32_execute, stores_si32_stack_pop_count, stores_si32_translate,
};
/// Alchemy opcode behavior (Java `*Ins` classes, one enum variant each).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlchemyBehavior {
    /// `Li8` (Java `Li8Ins`).
    Li8,
    /// `Li16` (Java `Li16Ins`).
    Li16,
    /// `Li32` (Java `Li32Ins`).
    Li32,
    /// `Lf32` (Java `Lf32Ins`).
    Lf32,
    /// `Lf64` (Java `Lf64Ins`).
    Lf64,
    /// `Si8` (Java `Si8Ins`).
    Si8,
    /// `Si16` (Java `Si16Ins`).
    Si16,
    /// `Si32` (Java `Si32Ins`).
    Si32,
    /// `Sf32` (Java `Sf32Ins`).
    Sf32,
    /// `Sf64` (Java `Sf64Ins`).
    Sf64,
    /// `Sxi1` (Java `Sxi1Ins`).
    Sxi1,
    /// `Sxi8` (Java `Sxi8Ins`).
    Sxi8,
    /// `Sxi16` (Java `Sxi16Ins`).
    Sxi16,
}

impl AlchemyTypeIns for AlchemyBehavior {}

impl InsBehavior for AlchemyBehavior {
    fn definition(&self) -> InstructionDefinition {
        match self {
            Self::Li8 => loads_li8_definition(),
            Self::Li16 => loads_li16_definition(),
            Self::Li32 => loads_li32_definition(),
            Self::Lf32 => loads_lf32_definition(),
            Self::Lf64 => loads_lf64_definition(),
            Self::Si8 => stores_si8_definition(),
            Self::Si16 => stores_si16_definition(),
            Self::Si32 => stores_si32_definition(),
            Self::Sf32 => stores_sf32_definition(),
            Self::Sf64 => stores_sf64_definition(),
            Self::Sxi1 => sign_extend_sxi1_definition(),
            Self::Sxi8 => sign_extend_sxi8_definition(),
            Self::Sxi16 => sign_extend_sxi16_definition(),
        }
    }

    fn translate(&self, ctx: &mut InsTranslateCtx) {
        match self {
            Self::Li8 => loads_li8_translate(ctx),
            Self::Li16 => loads_li16_translate(ctx),
            Self::Li32 => loads_li32_translate(ctx),
            Self::Lf32 => loads_lf32_translate(ctx),
            Self::Lf64 => loads_lf64_translate(ctx),
            Self::Si8 => stores_si8_translate(ctx),
            Self::Si16 => stores_si16_translate(ctx),
            Self::Si32 => stores_si32_translate(ctx),
            Self::Sf32 => stores_sf32_translate(ctx),
            Self::Sf64 => stores_sf64_translate(ctx),
            Self::Sxi1 => sign_extend_sxi1_translate(ctx),
            Self::Sxi8 => sign_extend_sxi8_translate(ctx),
            Self::Sxi16 => sign_extend_sxi16_translate(ctx),
        }
    }

    fn execute(
        &self,
        lda: &mut LocalDataArea,
        constants: &Avm2ConstantPool,
        ins: &Avm2Instruction,
    ) -> Result<bool, Avm2ExecutionException> {
        match self {
            Self::Li8 => loads_li8_execute(lda, constants, ins),
            Self::Li16 => loads_li16_execute(lda, constants, ins),
            Self::Li32 => loads_li32_execute(lda, constants, ins),
            Self::Lf32 => loads_lf32_execute(lda, constants, ins),
            Self::Lf64 => loads_lf64_execute(lda, constants, ins),
            Self::Si8 => stores_si8_execute(lda, constants, ins),
            Self::Si16 => stores_si16_execute(lda, constants, ins),
            Self::Si32 => stores_si32_execute(lda, constants, ins),
            Self::Sf32 => stores_sf32_execute(lda, constants, ins),
            Self::Sf64 => stores_sf64_execute(lda, constants, ins),
            Self::Sxi1 => Ok(sign_extend_sxi1_execute(lda, constants, ins)),
            Self::Sxi8 => Ok(sign_extend_sxi8_execute(lda, constants, ins)),
            Self::Sxi16 => Ok(sign_extend_sxi16_execute(lda, constants, ins)),
        }
    }

    fn stack_pop_count(&self, ins: &Avm2Instruction, abc: Option<&Abc>) -> i32 {
        match self {
            Self::Li8 => loads_li8_stack_pop_count(ins, abc),
            Self::Li16 => loads_li16_stack_pop_count(ins, abc),
            Self::Li32 => loads_li32_stack_pop_count(ins, abc),
            Self::Lf32 => loads_lf32_stack_pop_count(ins, abc),
            Self::Lf64 => loads_lf64_stack_pop_count(ins, abc),
            Self::Si8 => stores_si8_stack_pop_count(ins, abc),
            Self::Si16 => stores_si16_stack_pop_count(ins, abc),
            Self::Si32 => stores_si32_stack_pop_count(ins, abc),
            Self::Sf32 => stores_sf32_stack_pop_count(ins, abc),
            Self::Sf64 => stores_sf64_stack_pop_count(ins, abc),
            Self::Sxi1 => sign_extend_sxi1_stack_pop_count(ins, abc),
            Self::Sxi8 => sign_extend_sxi8_stack_pop_count(ins, abc),
            Self::Sxi16 => sign_extend_sxi16_stack_pop_count(ins, abc),
        }
    }

    fn stack_push_count(&self, ins: &Avm2Instruction, abc: Option<&Abc>) -> i32 {
        match self {
            Self::Si8 | Self::Si16 | Self::Si32 | Self::Sf32 | Self::Sf64 => {
                self.definition().stack_push
            }
            Self::Li8 => loads_li8_stack_push_count(ins, abc),
            Self::Li16 => loads_li16_stack_push_count(ins, abc),
            Self::Li32 => loads_li32_stack_push_count(ins, abc),
            Self::Lf32 => loads_lf32_stack_push_count(ins, abc),
            Self::Lf64 => loads_lf64_stack_push_count(ins, abc),
            Self::Sxi1 => sign_extend_sxi1_stack_push_count(ins, abc),
            Self::Sxi8 => sign_extend_sxi8_stack_push_count(ins, abc),
            Self::Sxi16 => sign_extend_sxi16_stack_push_count(ins, abc),
        }
    }
}
