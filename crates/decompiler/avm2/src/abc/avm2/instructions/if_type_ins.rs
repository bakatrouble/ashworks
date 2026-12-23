// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.IfTypeIns`:
//! conditional-jump interface (`translateInverted`).
//! The `safe` default is an empty body, mirroring the
//! Java implementations whose bodies are empty or
//! commented out upstream.

use super::ins_behavior::{InsBehavior, InsTranslateCtx};

/// If-type instruction (Java `IfTypeIns`).
pub trait IfTypeIns: InsBehavior {
    /// Translates the instruction as inverted (Java
    /// `translateInverted`; stack/localRegs/ins are read
    /// from `ctx`).
    fn translate_inverted(&self, _ctx: &mut InsTranslateCtx) {}
}

/// Whether an opcode is an if-type instruction (Java
/// `instanceof IfTypeIns`).
#[must_use]
pub fn is_if_type(code: i32) -> bool {
    use super::avm2_instructions;
    matches!(
        code,
        avm2_instructions::Jump
            | avm2_instructions::IfTrue
            | avm2_instructions::IfFalse
            | avm2_instructions::IfEq
            | avm2_instructions::IfNe
            | avm2_instructions::IfLt
            | avm2_instructions::IfLe
            | avm2_instructions::IfGt
            | avm2_instructions::IfGe
            | avm2_instructions::IfStrictEq
            | avm2_instructions::IfStrictNe
            | avm2_instructions::IfNLt
            | avm2_instructions::IfNLe
            | avm2_instructions::IfNGt
            | avm2_instructions::IfNGe
    )
}
