// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.SetSuperIns.java`.
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

use super::super::ins_behavior::{InsBehavior, InsTranslateCtx};

use super::super::ins_behavior::executing_helpers::multiname_stack_extra;
use super::super::ins_behavior::resolve_multiname_translate;
use super::super::set_type_ins::handle_result;
use super::get_property_ins::resolve_property_type;

use crate::flash::abc::avm2::model::get_super_avm2_item::GetSuperAvm2Item;
use crate::flash::abc::avm2::model::set_super_avm2_item::SetSuperAvm2Item;
use crate::graph::graph_target_item::{GraphTargetItem, objects_value_equals};
use crate::graph::model::compoundable_binary_op::binary_op_sides;

/// SetSuper instruction behavior (Java `SetSuperIns`).
pub struct SetSuperIns;

impl InsBehavior for SetSuperIns {
    fn definition(&self) -> InstructionDefinition {
        super::super::instruction_set_at(
            crate::flash::abc::avm2::instructions::avm2_instructions::SetSuper,
        )
        .cloned()
        .unwrap_or_else(|| {
            InstructionDefinition::unknown(
                crate::flash::abc::avm2::instructions::avm2_instructions::SetSuper,
            )
        })
    }

    fn translate(&self, ctx: &mut InsTranslateCtx) {
        ctx.stack.allow_swap(ctx.output);
        let multiname_index = ctx.operand(0);
        let value = ctx.pop_required();
        let multiname = resolve_multiname_translate(ctx, true, multiname_index);
        let obj = ctx.pop_required();
        let resolution = resolve_property_type(ctx, obj.as_ref(), &multiname);

        let mut result = SetSuperAvm2Item::new(
            Some(ctx.ins_rc()),
            ctx.line_start_instruction.clone(),
            Some(value.clone_box()),
            obj.clone_box(),
            Box::new(multiname.clone()),
            Some(resolution.type_item.clone_box()),
            Some(resolution.call_type.clone_box()),
            resolution.is_static,
        );

        let not_coerced =
            crate::graph::graph_target_item::target_base::not_coerced_no_dup_ref(value.as_ref());
        if !obj.has_side_effect()
            && !multiname.has_side_effect()
            && let Some((left, right, operator)) = binary_op_sides(not_coerced)
        {
            let left_not_coerced = left.get_not_coerced();
            if let Some(get_super) = left_not_coerced.as_any().downcast_ref::<GetSuperAvm2Item>()
                && objects_value_equals(
                    obj.get_through_duplicate().as_ref(),
                    get_super.object.get_through_duplicate().as_ref(),
                )
                && objects_value_equals(&multiname, &*get_super.property_name)
            {
                result.set_compound_value(Some(right));
                result.set_compound_operator(Some(operator));
            }
        }

        handle_result(
            value,
            ctx.stack,
            ctx.output,
            ctx.local_reg_types,
            ctx.line_start_instruction.clone(),
            Box::new(result),
            -1,
            resolution.type_item,
        );
    }

    fn stack_pop_count(&self, ins: &Avm2Instruction, abc: Option<&abc::structured::Abc>) -> i32 {
        let multiname_index = ins.operands.first().copied().unwrap_or(0);
        2 + multiname_stack_extra(abc, multiname_index)
    }
}
