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
    )
}
