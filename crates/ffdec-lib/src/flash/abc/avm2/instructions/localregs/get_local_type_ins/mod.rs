// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.localregs.GetLocalTypeIns`:
//! abstract base trait (`execute` + register id +
//! `translate` in the `translate` submodule, with the
//! unsigned-post-update fold in `fold_unsigned`).

pub mod fold_unsigned;
pub mod splices;
pub mod splices_chained;
pub mod translate;

use std::rc::Rc;

use crate::flash::EcmaValue;
use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::ins_behavior::InsBehavior;
use crate::flash::abc::avm2::local_data_area::LocalDataArea;
use crate::graph::graph_target_item::GraphTargetItem;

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

/// Whether an opcode is a getlocal-family instruction
/// (Java `instanceof GetLocalTypeIns`).
#[must_use]
pub fn is_get_local_type(code: i32) -> bool {
    use crate::flash::abc::avm2::instructions::avm2_instructions;
    matches!(
        code,
        avm2_instructions::GetLocal
            | avm2_instructions::GetLocal0
            | avm2_instructions::GetLocal1
            | avm2_instructions::GetLocal2
            | avm2_instructions::GetLocal3
    )
}

/// Typed instruction handle of an AVM2 item (Java
/// `getSrc()` narrowed to `AVM2Instruction` where Java
/// casts); only the concrete item types the getlocal
/// rewrites inspect are recognized.
#[must_use]
pub fn typed_src_of<T: GraphTargetItem + ?Sized>(item: &T) -> Option<Rc<Avm2Instruction>> {
    use crate::flash::abc::avm2::model::avm2_item::Avm2Item;
    use crate::flash::abc::avm2::model::decrement_avm2_item::DecrementAvm2Item;
    use crate::flash::abc::avm2::model::increment_avm2_item::IncrementAvm2Item;
    use crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
    use crate::flash::abc::avm2::model::set_property_avm2_item::SetPropertyAvm2Item;

    let any = item.as_any();
    if let Some(item) = any.downcast_ref::<SetLocalAvm2Item>() {
        return item.typed_instruction();
    }
    if let Some(item) = any.downcast_ref::<SetPropertyAvm2Item>() {
        return item.typed_instruction();
    }
    if let Some(item) = any.downcast_ref::<IncrementAvm2Item>() {
        return item.typed_instruction();
    }
    if let Some(item) = any.downcast_ref::<DecrementAvm2Item>() {
        return item.typed_instruction();
    }
    None
}
