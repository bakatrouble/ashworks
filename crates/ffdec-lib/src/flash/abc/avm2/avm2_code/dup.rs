// SPDX-License-Identifier: LGPL-3.0-or-later
//! `Avm2Code` value duplication (split of `mod` for the
//! layout limit).

use super::Avm2Code;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;

impl Avm2Code {
    /// Field-wise value copy (bytecode duplication;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn dup(&self) -> Self {
        Self {
            code: self.code.iter().map(Avm2Instruction::dup).collect(),
            to_source_count: self.to_source_count,
        }
    }
}
