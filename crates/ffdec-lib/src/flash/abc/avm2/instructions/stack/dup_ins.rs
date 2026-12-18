// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.stack.DupIns`.

use std::rc::Rc;

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
use crate::flash::abc::avm2::local_data_area::LocalDataArea;

use super::super::ins_behavior::{InsBehavior, InsTranslateCtx, pop_operand};

/// Dup instruction behavior (Java pushes the same item object twice; the port clones, per the port-wide clone limitation) (Java `DupIns`).
pub struct DupIns;

impl InsBehavior for DupIns {
    fn definition(&self) -> InstructionDefinition {
        super::super::instruction_set_at(
            crate::flash::abc::avm2::instructions::avm2_instructions::Dup,
        )
        .cloned()
        .unwrap_or_else(|| {
            InstructionDefinition::unknown(
                crate::flash::abc::avm2::instructions::avm2_instructions::Dup,
            )
        })
    }

    fn translate(&self, ctx: &mut InsTranslateCtx) {
        let value = ctx.pop_required();
        let ins_rc: Rc<Avm2Instruction> = ctx.ins_rc();
        let line_start = ctx
            .line_start_instruction
            .clone()
            .map(|ins| ins as Rc<dyn crate::graph::graph_source_item::GraphSourceItem>);
        // Java `temp` variable: 0 for the activation/exception
        // branch, the newly allocated temp index otherwise; the
        // trailing DuplicateItem carries it (DupIns.java
        // translate). Passing 0 unconditionally made the item
        // render `§§dup(<whole subtree>)` on every dup use
        // (FLEX-250 exponential rendering).
        let mut temp_index = 0;
        if value.is_simple_value() {
            ctx.stack.push(value.clone_box());
            ctx.stack.push(value);
            return;
        }
        if value.as_any().downcast_ref::<crate::flash::abc::avm2::model::new_activation_avm2_item::NewActivationAvm2Item>().is_some()
            || value.as_any().downcast_ref::<crate::flash::abc::avm2::model::clauses::exception_avm2_item::ExceptionAvm2Item>().is_some()
        {
            ctx.stack.push(value.clone_box());
        } else if let Some(temp) = crate::graph::model::has_temp_index::temp_index_of(value.as_ref()) {
            for command in ctx.output.iter_mut().rev() {
                if let Some(set_temp) = command.as_any_mut().downcast_mut::<crate::graph::model::set_temporary_item::SetTemporaryItem>()
                    && set_temp.temp_index == temp
                {
                    set_temp.ref_count += 1;
                    break;
                }
            }
            ctx.stack.push(value.clone_box());
            ctx.stack.push(Box::new(crate::graph::model::duplicate_item::DuplicateItem::new(
                Some(crate::flash::abc::avm2::graph::avm2_graph_target_dialect::Avm2GraphTargetDialect::instance()),
                Some(ins_rc.clone()),
                line_start.clone(),
                value,
                temp,
            )));
            return;
        } else {
            *ctx.max_temp_index += 1;
            temp_index = *ctx.max_temp_index;
            let temp = temp_index;
            ctx.stack.finish_block(ctx.output);
            ctx.stack.add_to_output(Box::new(crate::graph::model::set_temporary_item::SetTemporaryItem::new(
                Some(crate::flash::abc::avm2::graph::avm2_graph_target_dialect::Avm2GraphTargetDialect::instance()),
                Some(ins_rc.clone()),
                line_start.clone(),
                value.clone_box(),
                temp,
                "dup",
                2,
            )));
            ctx.stack.finish_block(ctx.output);
            ctx.stack.push(Box::new(crate::graph::model::duplicate_source_item::DuplicateSourceItem::new(
                Some(crate::flash::abc::avm2::graph::avm2_graph_target_dialect::Avm2GraphTargetDialect::instance()),
                Some(ins_rc.clone()),
                line_start.clone(),
                value.clone_box(),
                temp,
            )));
        }
        ctx.stack.push(Box::new(crate::graph::model::duplicate_item::DuplicateItem::new(
            Some(crate::flash::abc::avm2::graph::avm2_graph_target_dialect::Avm2GraphTargetDialect::instance()),
            Some(ins_rc),
            line_start,
            value,
            temp_index,
        )));
    }

    fn execute(
        &self,
        lda: &mut LocalDataArea,
        _constants: &Avm2ConstantPool,
        _ins: &Avm2Instruction,
    ) -> Result<bool, Avm2ExecutionException> {
        let obj = pop_operand(lda);
        lda.operand_stack.push(obj.clone());
        lda.operand_stack.push(obj);
        Ok(true)
    }

    fn stack_pop_count(&self, _ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        1
    }

    fn stack_push_count(&self, _ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        2
    }
}
