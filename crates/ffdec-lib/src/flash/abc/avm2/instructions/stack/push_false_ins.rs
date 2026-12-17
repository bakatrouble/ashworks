// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.stack.PushFalseIns`.

use std::rc::Rc;

use crate::flash::EcmaValue;
use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
use crate::flash::abc::avm2::local_data_area::LocalDataArea;

use super::super::ins_behavior::{InsBehavior, InsTranslateCtx};

/// Push-false instruction behavior (Java `PushFalseIns`).
pub struct PushFalseIns;

impl InsBehavior for PushFalseIns {
    fn definition(&self) -> InstructionDefinition {
        super::super::instruction_set_at(
            crate::flash::abc::avm2::instructions::avm2_instructions::PushFalse,
        )
        .cloned()
        .unwrap_or_else(|| {
            InstructionDefinition::unknown(
                crate::flash::abc::avm2::instructions::avm2_instructions::PushFalse,
            )
        })
    }

    fn translate(&self, ctx: &mut InsTranslateCtx) {
        ctx.stack.push(Box::new(crate::graph::model::false_item::FalseItem::new(
            Some(crate::flash::abc::avm2::graph::avm2_graph_target_dialect::Avm2GraphTargetDialect::instance()),
            Some(ctx.ins_rc() as Rc<dyn crate::graph::graph_source_item::GraphSourceItem>),
            ctx.line_start_instruction.clone().map(|ins| ins as Rc<dyn crate::graph::graph_source_item::GraphSourceItem>),
        )));
    }

    fn execute(
        &self,
        lda: &mut LocalDataArea,
        _constants: &Avm2ConstantPool,
        _ins: &Avm2Instruction,
    ) -> Result<bool, Avm2ExecutionException> {
        lda.operand_stack.push(EcmaValue::Bool(false));
        Ok(true)
    }

    fn stack_pop_count(&self, _ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        0
    }

    fn stack_push_count(&self, _ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        1
    }
}
