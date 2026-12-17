// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.construction.NewClassIns`.

use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

use super::super::ins_behavior::{InsBehavior, InsTranslateCtx};

use crate::flash::abc::avm2::model::unparsed_avm2_item::UnparsedAvm2Item;
use crate::flash::helpers::graph_text_writer::GraphTextWriter;
use crate::graph::model::duplicate_source_item::DuplicateSourceItem;
use crate::graph::model::set_temporary_item::SetTemporaryItem;

/// NewClass instruction behavior (Java `NewClassIns`).
pub struct NewClassIns;

impl InsBehavior for NewClassIns {
    fn definition(&self) -> InstructionDefinition {
        super::super::instruction_set_at(
            crate::flash::abc::avm2::instructions::avm2_instructions::NewClass,
        )
        .cloned()
        .unwrap_or_else(|| {
            InstructionDefinition::unknown(
                crate::flash::abc::avm2::instructions::avm2_instructions::NewClass,
            )
        })
    }

    fn translate(&self, ctx: &mut InsTranslateCtx) {
        let cls_index = ctx.operand(0);
        let obj = ctx.pop_required();

        if let Some(ds) = obj.as_any().downcast_ref::<DuplicateSourceItem>()
            && let Some(st) = ctx
                .output
                .last()
                .and_then(|item| item.as_any().downcast_ref::<SetTemporaryItem>())
            && ds.temp_index == st.temp_index
        {
            ctx.output.pop();
            ctx.stack.move_to_stack(ctx.output);
        }

        // Java renders the base type through a
        // HighlightedTextWriter with a LocalData built
        // for clsIndex (LocalData.create); the port clones
        // the printing local data with class_index set.
        let mut local_data = ctx.local_data.clone();
        local_data.class_index = cls_index;
        let mut writer = GraphTextWriter::new();
        obj.append_to(&mut writer, &local_data);
        let base_type = writer.as_str().to_string();

        let class_name = ctx
            .local_data
            .abc
            .as_deref()
            .and_then(|abc| {
                abc.instances
                    .get(usize::try_from(cls_index).ok()?)
                    .map(|instance| instance.name)
            })
            .and_then(|name_index| {
                let name_index = i32::try_from(name_index).ok()?;
                ctx.local_data.constants_avm2.as_ref().map(|constants| {
                    constants.multiname_get_name(
                        name_index,
                        &ctx.local_data.used_deobfuscations,
                        &ctx.local_data.fully_qualified_names,
                        false,
                        true,
                    )
                })
            })
            .unwrap_or_default();

        ctx.stack.push(Box::new(UnparsedAvm2Item::new(
            Some(ctx.ins_rc()),
            ctx.line_start_instruction.clone(),
            format!("\u{00a7}\u{00a7}newclass({class_name},{base_type})"),
        )));
    }

    fn stack_pop_count(&self, _ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        1
    }

    fn stack_push_count(&self, _ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        1
    }
}
