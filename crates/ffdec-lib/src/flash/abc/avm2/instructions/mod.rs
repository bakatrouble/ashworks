// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions`
//! (instruction definitions; see the file map). Per-opcode
//! execute/verify/translate classes land with the AVM2Code
//! slice; the definition *data* table is generated from the
//! Java sources (see `generated/definition_table.rs`).

use std::sync::OnceLock;

pub mod alchemy;
pub mod alchemy_type_ins;
pub mod arithmetic;
pub mod asm_render;
pub mod avm2_instruction;
pub mod avm2_instruction_flag;
pub mod avm2_instructions;
pub mod bitwise;
pub mod comparison;
pub mod construction;
pub mod debug;
pub mod executing;
pub mod generated;
pub mod if_type_ins;
pub mod ins_behavior;
pub mod instruction_definition;
pub mod jumps;
pub mod localregs;
pub mod multiname_render;
pub mod other;
pub mod set_type_ins;
pub mod stack;
pub mod types;
pub mod xml;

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
    static SET: OnceLock<Vec<InstructionDefinition>> = OnceLock::new();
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
