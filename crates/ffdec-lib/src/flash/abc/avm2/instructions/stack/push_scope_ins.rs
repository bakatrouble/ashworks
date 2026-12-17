// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.stack.PushScopeIns`.

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
use crate::flash::abc::avm2::local_data_area::LocalDataArea;
use crate::graph::graph_target_item::GraphTargetItem;

use super::super::ins_behavior::{InsBehavior, InsTranslateCtx, pop_operand};

/// Push-scope instruction behavior (Java `PushScopeIns`).
pub struct PushScopeIns;

impl InsBehavior for PushScopeIns {
    fn definition(&self) -> InstructionDefinition {
        super::super::instruction_set_at(
            crate::flash::abc::avm2::instructions::avm2_instructions::PushScope,
        )
        .cloned()
        .unwrap_or_else(|| {
            InstructionDefinition::unknown(
                crate::flash::abc::avm2::instructions::avm2_instructions::PushScope,
            )
        })
    }

    fn translate(&self, ctx: &mut InsTranslateCtx) {
        let top = ctx.pop_required();
        // Hack for catch inside catch (Java): unregister this
        // getlocal's usages from setLocalPosToGetLocalPos.
        if let Some(local_reg) = top.as_any().downcast_ref::<crate::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item>()
            && let Some(src) = local_reg.get_src()
            && let Some(code) = &ctx.code
            && let Ok(get_local_ip) = code.adr2pos(src.get_address())
        {
            let mut usages = ctx.set_local_pos_to_get_local_pos.borrow_mut();
            for set in usages.values_mut() {
                set.remove(&get_local_ip);
            }
        }
        ctx.local_scope_stack.push(top);
    }

    fn execute(
        &self,
        lda: &mut LocalDataArea,
        _constants: &Avm2ConstantPool,
        _ins: &Avm2Instruction,
    ) -> Result<bool, Avm2ExecutionException> {
        let value = pop_operand(lda);
        lda.scope_stack.push(value);
        Ok(true)
    }

    fn stack_pop_count(&self, _ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        1
    }

    fn stack_push_count(&self, _ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        0
    }

    fn is_not_compile_time_supported(&self) -> bool {
        true
    }

    fn scope_stack_delta(
        &self,
        _ins: &Avm2Instruction,
        _abc: Option<&abc::structured::Abc>,
    ) -> i32 {
        1
    }
}
