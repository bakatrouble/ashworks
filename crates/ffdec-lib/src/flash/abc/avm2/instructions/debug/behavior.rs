// SPDX-License-Identifier: LGPL-3.0-or-later
#![allow(unused_imports, reason = "behavior enum imports vary by package")]
//! Per-package behavior enum (FLEX-264 S5): one variant per Java `*Ins`
//! class in `debug`; dispatch delegates to the grouped body modules.

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
use crate::flash::abc::avm2::local_data_area::LocalDataArea;
use abc::structured::Abc;

/// `debug` opcode behavior (Java `*Ins` classes, one variant each).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DebugBehavior {
    /// `DebugFileIns` (Java `DebugFileIns`).
    DebugFileIns,
    /// `DebugIns` (Java `DebugIns`).
    DebugIns,
    /// `DebugLineIns` (Java `DebugLineIns`).
    DebugLineIns,
}

impl InsBehavior for DebugBehavior {
    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn definition(&self) -> InstructionDefinition {
        match self {
            Self::DebugFileIns => super::debug_file_ins::DebugFileIns.definition(),
            Self::DebugIns => super::debug_ins::DebugIns.definition(),
            Self::DebugLineIns => super::debug_line_ins::DebugLineIns.definition(),
        }
    }
    #[allow(
        unused_variables,
        reason = "enum dispatch uses all parameters across variants"
    )]
    fn execute(
        &self,
        lda: &mut LocalDataArea,
        constants: &Avm2ConstantPool,
        ins: &Avm2Instruction,
    ) -> Result<bool, Avm2ExecutionException> {
        match self {
            Self::DebugFileIns => super::debug_file_ins::DebugFileIns.execute(lda, constants, ins),
            Self::DebugIns => super::debug_ins::DebugIns.execute(lda, constants, ins),
            Self::DebugLineIns => super::debug_line_ins::DebugLineIns.execute(lda, constants, ins),
        }
    }
}
