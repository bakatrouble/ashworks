// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.stack.PushIntegerTypeIns`
//! (Java marker interface implemented by the
//! pushint/pushuint/pushbyte/pushshort definitions).

use super::super::ins_behavior::InsBehavior;

/// Marker for integer-push instructions (Java
/// `PushIntegerTypeIns`).
pub trait PushIntegerTypeIns: InsBehavior {}

/// Whether an opcode is an integer-push instruction
/// (Java `instanceof PushIntegerTypeIns`).
#[must_use]
pub fn is_push_integer_type(code: i32) -> bool {
    use crate::flash::abc::avm2::instructions::avm2_instructions;
    matches!(
        code,
        avm2_instructions::PushInt
            | avm2_instructions::PushUInt
            | avm2_instructions::PushByte
            | avm2_instructions::PushShort
    )
}
