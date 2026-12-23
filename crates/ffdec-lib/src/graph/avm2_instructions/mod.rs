// SPDX-License-Identifier: LGPL-3.0-or-later
//! AVM2 instruction data layer (opcode constants, instruction
//! definitions and the generated definition table, the
//! decoded-instruction struct, and the ASM render helpers):
//! graph-layer data shared by the AVM2 item model; the
//! per-opcode execute/verify/translate behaviors stay on the
//! dialect side (`flash::abc::avm2::instructions` groups).

pub mod asm_render;
pub mod avm2_instruction;
pub mod avm2_instruction_flag;
pub mod avm2_instructions;
pub mod generated;
pub mod instruction_definition;
pub mod multiname_render;
pub mod number_context;
pub mod set_type_ins;

pub use avm2_instruction::Avm2Instruction;
pub use avm2_instruction_flag::Avm2InstructionFlag;
pub use instruction_definition::InstructionDefinition;

use generated::definition_table::ALL_INSTRUCTION_SET;

/// The 256-entry instruction set (Java
/// `AVM2Code.instructionSet`, built with the upstream
/// flag-preference rules; null slots become unknown
/// instructions). Out-of-range codes are skipped (Java
/// would throw `ArrayIndexOutOfBounds`).
#[must_use]
pub fn instruction_set() -> &'static [InstructionDefinition] {
    static SET: std::sync::OnceLock<Vec<InstructionDefinition>> = std::sync::OnceLock::new();
    SET.get_or_init(|| {
        let mut set: Vec<Option<InstructionDefinition>> = vec![None; 256];
        for candidate in ALL_INSTRUCTION_SET.iter().flatten() {
            if candidate.code < 0 || candidate.code >= 256 {
                continue;
            }
            let slot = usize::try_from(candidate.code).unwrap_or(0);
            let replace = match &set[slot] {
                None => true,
                Some(current) => {
                    (current.has_flag(Avm2InstructionFlag::NoFlashPlayer)
                        && !candidate.has_flag(Avm2InstructionFlag::NoFlashPlayer))
                        || (current.has_flag(Avm2InstructionFlag::Es4NumericsMinor)
                            && !candidate.has_flag(Avm2InstructionFlag::Es4NumericsMinor))
                        || (current.has_flag(Avm2InstructionFlag::FloatMajor)
                            && !candidate.has_flag(Avm2InstructionFlag::FloatMajor))
                }
            };
            if replace {
                set[slot] = Some((*candidate).clone());
            }
        }
        set.into_iter()
            .enumerate()
            .map(|(code, slot)| {
                slot.unwrap_or_else(|| {
                    InstructionDefinition::unknown(i32::try_from(code).unwrap_or(i32::MAX))
                })
            })
            .collect()
    })
}

/// Definition for an opcode byte (Java
/// `instructionSet[code]`).
#[must_use]
pub fn instruction_set_at(code: i32) -> Option<&'static InstructionDefinition> {
    if !(0..256).contains(&code) {
        return None;
    }
    instruction_set().get(usize::try_from(code).ok()?)
}
