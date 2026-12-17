// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.decimalsupport.DecLocalPIns.java`.
use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::exceptions::avm2_verify_error_exception::Avm2VerifyErrorException;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
use crate::flash::abc::avm2::local_data_area::LocalDataArea;

use super::super::super::ins_behavior::executing_helpers::verify_no_flash_player;
use super::super::super::ins_behavior::{InsBehavior, InsTranslateCtx};

use crate::flash::abc::avm2::model::dec_local_avm2_item::DecLocalAvm2Item;
use crate::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
use crate::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
use crate::flash::abc::avm2::model::operations::subtract_avm2_item::SubtractAvm2Item;
use crate::flash::abc::avm2::model::post_decrement_avm2_item::PostDecrementAvm2Item;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::type_item::TypeItem;

/// DecLocalPIns instruction behavior (Java `DecLocalPIns`).
pub struct DecLocalPIns;

impl InsBehavior for DecLocalPIns {
    fn definition(&self) -> InstructionDefinition {
        super::super::super::instruction_set_at(
            crate::flash::abc::avm2::instructions::avm2_instructions::DecLocalP,
        )
        .cloned()
        .unwrap_or_else(|| {
            InstructionDefinition::unknown(
                crate::flash::abc::avm2::instructions::avm2_instructions::DecLocalP,
            )
        })
    }

    fn verify(
        &self,
        lda: &LocalDataArea,
        constants: &Avm2ConstantPool,
        ins: &Avm2Instruction,
    ) -> Result<(), Avm2VerifyErrorException> {
        verify_no_flash_player(&self.definition(), lda, constants, ins)
    }

    fn stack_pop_count(&self, _ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        0
    }

    fn stack_push_count(&self, _ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        0
    }

    fn translate(&self, ctx: &mut InsTranslateCtx) {
        // Same shape as IncLocalIns (upstream comment),
        // with the decimal type and the register operand
        // at index 1 (index 0 is the number context).
        let reg_id = ctx.operand(1);
        let decimal_type =
            || Box::new(TypeItem::from_name(Some("decimal"))) as Box<dyn GraphTargetItem>;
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
                Some(decimal_type()),
            )));
            is_post = true;
        }
        if !is_post {
            ctx.stack.add_to_output(Box::new(DecLocalAvm2Item::new(
                Some(ctx.ins_rc()),
                ctx.line_start_instruction.clone(),
                reg_id,
                Some(decimal_type()),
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
}
