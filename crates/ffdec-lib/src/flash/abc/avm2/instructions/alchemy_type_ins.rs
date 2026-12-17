// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.alchemy.AlchemyTypeIns`:
//! marker interface for domain-memory instructions.
//! The Java `ALCHEMY_PACKAGE` constant ports as
//! [`AlchemyTypeIns::alchemy_package`] (a fresh
//! `DottedChain` per call).

use crate::graph::dotted_chain::DottedChain;

use super::ins_behavior::InsBehavior;

/// Alchemy package name (Java
/// `ALCHEMY_PACKAGE`).
#[must_use]
pub fn alchemy_package() -> DottedChain {
    DottedChain::from_parts(&["avm2", "intrinsics", "memory"])
}

/// Alchemy instruction (Java `AlchemyTypeIns`).
pub trait AlchemyTypeIns: InsBehavior {
    /// Alchemy package name (Java `ALCHEMY_PACKAGE`).
    #[must_use]
    fn alchemy_package() -> DottedChain {
        alchemy_package()
    }
}

/// Whether an opcode is an alchemy instruction (Java
/// `instanceof AlchemyTypeIns`).
#[must_use]
pub fn is_alchemy_type(code: i32) -> bool {
    use super::avm2_instructions;
    matches!(
        code,
        avm2_instructions::Li8
            | avm2_instructions::Li16
            | avm2_instructions::Li32
            | avm2_instructions::Lf32
            | avm2_instructions::Lf64
            | avm2_instructions::Si8
            | avm2_instructions::Si16
            | avm2_instructions::Si32
            | avm2_instructions::Sf32
            | avm2_instructions::Sf64
            | avm2_instructions::Sxi1
            | avm2_instructions::Sxi8
            | avm2_instructions::Sxi16
    )
}
