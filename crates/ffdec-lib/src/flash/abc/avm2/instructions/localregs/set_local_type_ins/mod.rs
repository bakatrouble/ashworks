// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.localregs.SetLocalTypeIns`:
//! abstract base trait (`execute` + register id +
//! `translate` in the `translate` submodule).

pub mod translate;

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, pop_operand};
use crate::flash::abc::avm2::local_data_area::LocalDataArea;

/// Set-local base (Java `SetLocalTypeIns`, also
/// implementing the `SetTypeIns` marker interface).
pub trait SetLocalTypeIns: InsBehavior {
    /// Register id (Java `getRegisterId`).
    fn register_id(&self, ins: &Avm2Instruction) -> i32;

    fn execute(
        &self,
        lda: &mut LocalDataArea,
        _constants: &Avm2ConstantPool,
        ins: &Avm2Instruction,
    ) -> Result<bool, Avm2ExecutionException> {
        let value = pop_operand(lda);
        lda.local_registers.insert(self.register_id(ins), value);
        Ok(true)
    }
}

/// Whether an opcode is a setlocal-family instruction
/// (Java `instanceof SetLocalTypeIns`).
#[must_use]
pub fn is_set_local_type(code: i32) -> bool {
    use crate::flash::abc::avm2::instructions::avm2_instructions;
    matches!(
        code,
        avm2_instructions::SetLocal
            | avm2_instructions::SetLocal0
            | avm2_instructions::SetLocal1
            | avm2_instructions::SetLocal2
            | avm2_instructions::SetLocal3
    )
}

/// Register id of a setlocal instruction (Java
/// `SetLocalTypeIns.getRegisterId`).
#[must_use]
pub fn set_local_register_id(ins: &Avm2Instruction) -> i32 {
    use crate::flash::abc::avm2::instructions::avm2_instructions;
    match ins.definition.code {
        avm2_instructions::SetLocal0 => 0,
        avm2_instructions::SetLocal1 => 1,
        avm2_instructions::SetLocal2 => 2,
        avm2_instructions::SetLocal3 => 3,
        _ => ins.operands.first().copied().unwrap_or(0),
    }
}
