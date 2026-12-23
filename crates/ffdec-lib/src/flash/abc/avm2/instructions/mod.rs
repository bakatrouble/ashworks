// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions`
//! (instruction definitions; see the file map). Per-opcode
//! execute/verify/translate classes land with the AVM2Code
//! slice; the definition *data* table is generated from the
//! Java sources (see `generated/definition_table.rs`).

pub mod alchemy;
pub mod alchemy_type_ins;
pub mod arithmetic;
/// Instruction data layer (defined in
/// `graph::avm2_instructions`); re-exported here for the
/// existing `instructions::` paths.
pub use crate::graph::avm2_instructions::asm_render;
pub use crate::graph::avm2_instructions::avm2_instruction;
pub use crate::graph::avm2_instructions::avm2_instruction_flag;
pub use crate::graph::avm2_instructions::opcodes as avm2_instructions;
pub mod bitwise;
pub mod comparison;
pub mod construction;
pub mod debug;
pub mod executing;
pub use crate::graph::avm2_instructions::generated;
pub mod if_type_ins;
pub mod ins_behavior;
pub use crate::graph::avm2_instructions::instruction_definition;
pub mod jumps;
pub mod localregs;
pub use crate::graph::avm2_instructions::multiname_render;
pub mod other;
pub use crate::graph::avm2_instructions::set_type_ins;
pub mod stack;
pub mod types;
pub mod xml;

pub use crate::graph::avm2_instructions::{instruction_set, instruction_set_at};
pub use avm2_instruction::Avm2Instruction;
pub use avm2_instruction_flag::Avm2InstructionFlag;
pub use instruction_definition::InstructionDefinition;
