// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.unknown.GetPropertyLateIns.java`.
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

use super::super::super::ins_behavior::InsBehavior;

/// GetPropertyLateIns instruction behavior (Java `GetPropertyLateIns`).
pub struct GetPropertyLateIns;

impl InsBehavior for GetPropertyLateIns {
    fn definition(&self) -> InstructionDefinition {
        super::super::super::instruction_set_at(0x67)
            .cloned()
            .unwrap_or_else(|| InstructionDefinition::unknown(0x67))
    }

    #[allow(
        clippy::expect_used,
        reason = "Java getStackPopCount throws UnsupportedOperationException for unknown opcodes"
    )]
    fn stack_pop_count(&self, _ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        panic!("Java throws UnsupportedOperationException for unknown opcode stack counts")
    }

    #[allow(
        clippy::expect_used,
        reason = "Java getStackPushCount throws UnsupportedOperationException for unknown opcodes"
    )]
    fn stack_push_count(&self, _ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        panic!("Java throws UnsupportedOperationException for unknown opcode stack counts")
    }

    // Not dispatched: this opcode's instruction-set
    // slot belongs to another class (commented out in
    // the upstream table or losing the preference
    // rules); the file is ported for census parity.
}
