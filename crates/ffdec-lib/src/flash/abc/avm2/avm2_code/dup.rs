// SPDX-License-Identifier: LGPL-3.0-or-later
//! `Avm2Code` value duplication (split of `mod` for the
//! layout limit).

use super::Avm2Code;

/// Dialect-side duplication on [`Avm2Code`] (the data
/// type lives in `graph::avm2_code`).
pub trait Avm2CodeDupExt {
    /// Field-wise value copy (bytecode duplication).
    #[must_use]
    fn dup(&self) -> Self;
}
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;

impl Avm2CodeDupExt for Avm2Code {
    /// Field-wise value copy (bytecode duplication;
    /// replaces the deleted `Clone` derive).
    fn dup(&self) -> Self {
        Self {
            code: self.code.iter().map(Avm2Instruction::dup).collect(),
            to_source_count: self.to_source_count,
        }
    }
}
