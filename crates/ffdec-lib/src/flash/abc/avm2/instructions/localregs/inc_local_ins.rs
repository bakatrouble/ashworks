// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.localregs.IncLocalIns`.
//! Upstream `execute` subtracts 1 for increment —\n//! preserved as written.

use crate::flash::EcmaValue;
use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
use crate::flash::abc::avm2::local_data_area::LocalDataArea;

use super::super::ins_behavior::{InsBehavior, InsTranslateCtx};

use crate::flash::abc::avm2::model::inc_local_avm2_item::IncLocalAvm2Item;
use crate::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
use crate::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
use crate::flash::abc::avm2::model::operations::add_avm2_item::AddAvm2Item;
use crate::flash::abc::avm2::model::post_increment_avm2_item::PostIncrementAvm2Item;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::type_item::TypeItem;

/// IncLocal instruction behavior (Java `IncLocalIns`).
pub struct IncLocalIns;

impl InsBehavior for IncLocalIns {
    fn definition(&self) -> InstructionDefinition {
        super::super::instruction_set_at(
            crate::flash::abc::avm2::instructions::avm2_instructions::IncLocal,
        )
        .cloned()
        .unwrap_or_else(|| {
            InstructionDefinition::unknown(
                crate::flash::abc::avm2::instructions::avm2_instructions::IncLocal,
            )
        })
    }

    fn translate(&self, ctx: &mut InsTranslateCtx) {
        let reg_id = ctx.operand(0);
        let mut is_post = false;
        if !ctx.stack.is_empty()
            && let Some(top_reg) = ctx
                .stack
                .peek()
                .and_then(|item| item.as_any().downcast_ref::<LocalRegAvm2Item>())
                .map(|item| item.reg_index)
            && top_reg == reg_id
        {
            let top = ctx.pop_required();
            ctx.stack.push(Box::new(PostIncrementAvm2Item::new(
                Some(ctx.ins_rc()),
                ctx.line_start_instruction.clone(),
                top,
                Some(Box::new(TypeItem::number())),
            )));
            is_post = true;
        }
        if !is_post {
            ctx.stack.add_to_output(Box::new(IncLocalAvm2Item::new(
                Some(ctx.ins_rc()),
                ctx.line_start_instruction.clone(),
                reg_id,
                Some(Box::new(TypeItem::number())),
            )));
        }
        if let Some(current) = ctx.local_regs.get(&reg_id).map(|item| item.clone_box()) {
            let updated = Box::new(AddAvm2Item::new(
                Some(ctx.ins_rc()),
                ctx.line_start_instruction.clone(),
                current,
                Box::new(IntegerValueAvm2Item::new(
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
                    1,
                )),
            )) as Box<dyn GraphTargetItem>;
            ctx.local_regs.insert(reg_id, updated);
        }
        *ctx.local_reg_assignment_ips.entry(reg_id).or_insert(0) += 1;
    }

    fn execute(
        &self,
        lda: &mut LocalDataArea,
        _constants: &Avm2ConstantPool,
        ins: &Avm2Instruction,
    ) -> Result<bool, Avm2ExecutionException> {
        let loc_reg_index = ins.operands.first().copied().unwrap_or(0);
        // Java reads a missing register as null (toNumber 0).
        let value = lda
            .local_registers
            .get(&loc_reg_index)
            .cloned()
            .unwrap_or(EcmaValue::Null);
        let updated = EcmaValue::Number(value.to_number() - 1.0);
        lda.local_registers.insert(loc_reg_index, updated);
        Ok(true)
    }
}
