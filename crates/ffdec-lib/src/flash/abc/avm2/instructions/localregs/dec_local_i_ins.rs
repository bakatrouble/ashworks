// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.localregs.DecLocalIIns`.

use crate::flash::EcmaValue;
use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
use crate::flash::abc::avm2::local_data_area::LocalDataArea;

use super::super::ins_behavior::{InsBehavior, InsTranslateCtx};

use crate::flash::abc::avm2::model::dec_local_avm2_item::DecLocalAvm2Item;
use crate::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
use crate::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
use crate::flash::abc::avm2::model::operations::subtract_avm2_item::SubtractAvm2Item;
use crate::flash::abc::avm2::model::post_decrement_avm2_item::PostDecrementAvm2Item;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::type_item::TypeItem;

/// DecLocalI instruction behavior (Java `DecLocalIIns`).
pub struct DecLocalIIns;

impl InsBehavior for DecLocalIIns {
    fn definition(&self) -> InstructionDefinition {
        super::super::instruction_set_at(
            crate::flash::abc::avm2::instructions::avm2_instructions::DecLocalI,
        )
        .cloned()
        .unwrap_or_else(|| {
            InstructionDefinition::unknown(
                crate::flash::abc::avm2::instructions::avm2_instructions::DecLocalI,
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
            ctx.stack.push(Box::new(PostDecrementAvm2Item::new(
                Some(ctx.ins_rc()),
                ctx.line_start_instruction.clone(),
                top,
                Some(Box::new(TypeItem::int())),
            )));
            is_post = true;
        }
        if !is_post {
            ctx.stack.add_to_output(Box::new(DecLocalAvm2Item::new(
                Some(ctx.ins_rc()),
                ctx.line_start_instruction.clone(),
                reg_id,
                Some(Box::new(TypeItem::int())),
            )));
        }
        if let Some(current) = ctx.local_regs.get(&reg_id).map(|item| item.clone_box()) {
            let updated = Box::new(SubtractAvm2Item::new(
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
        let updated = EcmaValue::Number(f64::from(value.to_int32().wrapping_sub(1)));
        lda.local_registers.insert(loc_reg_index, updated);
        Ok(true)
    }
}
