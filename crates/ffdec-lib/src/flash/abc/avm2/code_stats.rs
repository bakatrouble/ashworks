// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.CodeStats`
//! and `InstructionStats`, including the
//! `toString(writer, …)` printer (`to_string_into`).

use std::rc::Rc;

use ash_abc_core::structured::Abc;

use crate::flash::abc::avm2::avm2_code::Avm2Code;
use crate::flash::abc::avm2::avm2_code::stats::ins_stack_delta;
use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::helpers::graph_text_writer::GraphTextWriter;
use crate::graph::dotted_chain::DottedChain;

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

    /// Java `CodeStats.toString(writer, abc,
    /// fullyQualifiedNames)` (port name follows the
    /// `to_string_into` precedent; constants are
    /// taken from `abc` directly instead of a
    /// `LocalData.create` — documented adaptation).
    ///
    /// Java evaluation-order quirk preserved:
    /// `stats.ins.toString(writer, …)` appends the
    /// instruction text to the writer during
    /// argument evaluation and its return value
    /// (`GraphTextWriter.toString()` == `""`) is
    /// concatenated after the prefix, so each line
    /// is `<instruction text><i>:<stackpos><±delta>,<scopepos>    \n`.
    /// Java's dead `ms` max-stackpos tracking is
    /// not ported (never read after the loop).
    pub fn to_string_into(
        &self,
        writer: &mut GraphTextWriter,
        abc: &Rc<Abc>,
        fully_qualified_names: &[DottedChain],
    ) {
        writer.append(&format!(
            "Stats: maxstack={}, maxscope={}, maxlocal={}",
            self.max_stack, self.max_scope, self.max_local
        ));
        writer.new_line();
        let constants = Avm2ConstantPool::new(abc.clone());
        for (i, stats) in self.instruction_stats.iter().enumerate() {
            let delta = ins_stack_delta(&stats.ins, Some(abc));
            let mut ins_writer = GraphTextWriter::new();
            stats
                .ins
                .to_string_into(&mut ins_writer, &constants, fully_qualified_names);
            writer.append(ins_writer.as_str());
            let delta_text = if delta >= 0 {
                format!("+{delta}")
            } else {
                format!("{delta}")
            };
            writer.append(&format!(
                "{i}:{}{delta_text},{}    ",
                stats.stack_pos, stats.scope_pos
            ));
            writer.new_line();
        }
    }
}
