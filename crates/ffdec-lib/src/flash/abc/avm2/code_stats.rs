// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (data core) of
//! `com.jpexs.decompiler.flash.abc.avm2.CodeStats`
//! and `InstructionStats`. The Java
//! `CodeStats.toString(writer, …)` printer is
//! deferred with the ASM-export slice (needs
//! `LocalData.create` / instruction printing).

use crate::flash::abc::avm2::avm2_code::Avm2Code;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;

/// Per-instruction statistics (Java
/// `InstructionStats`).
#[derive(Debug, Clone)]
pub struct InstructionStats {
    /// Whether seen while walking (Java `seen`).
    pub seen: bool,
    /// Stack position before the instruction (Java
    /// `stackpos`).
    pub stack_pos: i32,
    /// Scope position before the instruction (Java
    /// `scopepos`).
    pub scope_pos: i32,
    /// Stack position after the instruction (Java
    /// `stackpos_after`).
    pub stack_pos_after: i32,
    /// Scope position after the instruction (Java
    /// `scopepos_after`).
    pub scope_pos_after: i32,
    /// Instruction (Java `ins`).
    pub ins: Avm2Instruction,
}

impl InstructionStats {
    /// Constructs stats for an instruction (Java
    /// constructor).
    #[must_use]
    pub fn new(ins: Avm2Instruction) -> Self {
        Self {
            seen: false,
            stack_pos: 0,
            scope_pos: 0,
            stack_pos_after: 0,
            scope_pos_after: 0,
            ins,
        }
    }
}

/// Code statistics (Java `CodeStats`).
#[derive(Debug, Clone)]
pub struct CodeStats {
    /// Maximum stack size (Java `maxstack`).
    pub max_stack: i32,
    /// Maximum scope size (Java `maxscope`).
    pub max_scope: i32,
    /// Number of local registers (Java `maxlocal`).
    pub max_local: i32,
    /// Initial scope size (Java `initscope`).
    pub init_scope: i32,
    /// Has set_dxns instruction (Java `has_set_dxns`).
    pub has_set_dxns: bool,
    /// Has activation instruction (Java
    /// `has_activation`).
    pub has_activation: bool,
    /// Instruction statistics (Java
    /// `instructionStats`).
    pub instruction_stats: Vec<InstructionStats>,
}

impl Default for CodeStats {
    fn default() -> Self {
        Self::new()
    }
}

impl CodeStats {
    /// Constructs empty statistics (Java default
    /// constructor).
    #[must_use]
    pub fn new() -> Self {
        Self {
            max_stack: 0,
            max_scope: 0,
            max_local: 1,
            init_scope: 0,
            has_set_dxns: false,
            has_activation: false,
            instruction_stats: Vec::new(),
        }
    }

    /// Constructs statistics over code (Java
    /// `CodeStats(AVM2Code)`).
    #[must_use]
    pub fn from_code(code: &Avm2Code) -> Self {
        Self {
            instruction_stats: code
                .code
                .iter()
                .cloned()
                .map(InstructionStats::new)
                .collect(),
            ..Self::new()
        }
    }
}
