// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.flash.abc.avm2.instructions.InstructionDefinition`
//! (data core): opcode, name, operand DAT types, throw flag,
//! flags, and constant stack counts. Per-opcode
//! execute/verify/translate behaviors live in the AVM2Code
//! slice; `dynamic_stack` entries have operand-dependent
//! counts in Java (placeholder zeros until then).

use super::avm2_instruction_flag::Avm2InstructionFlag;
use super::generated::definition_table::operand_type_to_string;

/// Instruction definition (Java `InstructionDefinition` data).
#[expect(
    clippy::struct_excessive_bools,
    reason = "InstructionDefinition carries canThrow/dynamicStack/isExitInstruction/ifType as separate definition fields beside the flags array; the generated opcode table sets each independently"
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstructionDefinition {
    /// Instruction code (Java `instructionCode`).
    pub code: i32,
    /// Instruction name (Java `instructionName`).
    pub name: &'static str,
    /// Operand DAT types (Java `operands`).
    pub operands: &'static [i32],
    /// Can throw exception (Java `canThrow`).
    pub can_throw: bool,
    /// Flags (Java `flags`).
    pub flags: &'static [Avm2InstructionFlag],
    /// Constant stack pop count (Java `getStackPopCount`
    /// constant overrides; 0 = Java default / dynamic).
    pub stack_pop: i32,
    /// Constant stack push count (Java `getStackPushCount`
    /// constant overrides; 0 = Java default / dynamic).
    pub stack_push: i32,
    /// Stack counts depend on operands/ABC in Java
    /// (non-constant overrides; counts are placeholders).
    pub dynamic_stack: bool,
    /// `isExitInstruction()` override returns true.
    pub is_exit_instruction: bool,
    /// Implements `IfTypeIns` marker (branch instructions).
    pub if_type: bool,
}

impl InstructionDefinition {
    /// Unknown-instruction fallback (Java
    /// `UnknownInstruction(i)`): name `instruction_<code>`.
    #[must_use]
    pub fn unknown(code: i32) -> InstructionDefinition {
        // SAFETY of leak: names are per-code small strings;
        // instruction_set() builds at most 256 of these once.
        let name: &'static str = Box::leak(format!("instruction_{code}").into_boxed_str());
        InstructionDefinition {
            code,
            name,
            operands: &[],
            can_throw: false,
            flags: &[],
            stack_pop: 0,
            stack_push: 0,
            dynamic_stack: false,
            is_exit_instruction: false,
            if_type: false,
        }
    }

    /// Whether a flag is present (Java `hasFlag`).
    #[must_use]
    pub fn has_flag(&self, flag: Avm2InstructionFlag) -> bool {
        self.flags.contains(&flag)
    }

    /// Stack delta (Java `getStackDelta`).
    #[must_use]
    pub fn stack_delta(&self) -> i32 {
        self.stack_push - self.stack_pop
    }

    /// Display form (Java `toString`): name + operand types.
    #[must_use]
    pub fn display_name(&self) -> String {
        let mut ret = self.name.to_string();
        for operand in self.operands {
            ret.push_str(&operand_type_to_string(*operand, true));
        }
        ret
    }
}
