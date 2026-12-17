// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.types.CoerceOrConvertTypeIns`
//! (Java interface; implementors also implement
//! `InsBehavior::target_type`).

use super::super::ins_behavior::InsBehavior;

/// Coerce-or-convert marker (Java
/// `CoerceOrConvertTypeIns`).
pub trait CoerceOrConvertTypeIns: InsBehavior {}

/// Whether an opcode is a coerce/convert instruction
/// (Java `instanceof CoerceOrConvertTypeIns`).
#[must_use]
pub fn is_coerce_or_convert_type(code: i32) -> bool {
    use crate::flash::abc::avm2::instructions::avm2_instructions;
    matches!(
        code,
        avm2_instructions::Coerce
            | avm2_instructions::CoerceA
            | avm2_instructions::CoerceO
            | avm2_instructions::CoerceS
            | avm2_instructions::ConvertB
            | avm2_instructions::ConvertD
            | avm2_instructions::ConvertI
            | avm2_instructions::ConvertO
            | avm2_instructions::ConvertS
            | avm2_instructions::ConvertU
            // deprecated package (slice 6d-13)
            | avm2_instructions::CoerceB
            | avm2_instructions::CoerceD
            | avm2_instructions::CoerceI
            | avm2_instructions::CoerceU
            // floatsupport package (6d-13)
            | avm2_instructions::ConvertF
            | avm2_instructions::ConvertF4
            // decimalsupport package (6d-13; ConvertM
            // shares opcode 0x79 with ConvertF, which
            // wins the slot -- the pattern would be
            // unreachable)
            | avm2_instructions::ConvertMP
    )
}
