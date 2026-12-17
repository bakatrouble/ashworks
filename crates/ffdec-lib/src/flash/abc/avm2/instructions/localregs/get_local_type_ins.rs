// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.localregs.GetLocalTypeIns`:
//! abstract base trait with `execute` + register id.
//! The `translate` peephole rewrites land in the
//! following slice; until then the getlocal family is
//! not registered in `behavior_for`.

use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;

use crate::flash::EcmaValue;
use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
use crate::flash::abc::avm2::local_data_area::LocalDataArea;

use super::super::ins_behavior::InsBehavior;

/// Get-local base (Java `GetLocalTypeIns`).
pub trait GetLocalTypeIns: InsBehavior {
    /// Register id (Java `getRegisterId`).
    fn register_id(&self, ins: &Avm2Instruction) -> i32;

    fn execute(
        &self,
        lda: &mut LocalDataArea,
        _constants: &Avm2ConstantPool,
        ins: &Avm2Instruction,
    ) -> Result<bool, Avm2ExecutionException> {
        let value = lda
            .local_registers
            .get(&self.register_id(ins))
            .cloned()
            .unwrap_or(EcmaValue::Undefined);
        lda.operand_stack.push(value);
        Ok(true)
    }
}
