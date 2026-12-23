// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.SetSlotIns`
//! (with `handleSetSlot`).

use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
use crate::flash::abc::avm2::instructions::set_type_ins::HandleResultInputs;
use crate::flash::abc::avm2::model::set_slot_avm2_item::SetSlotAvm2ItemInputs;
use crate::graph::item_enum::GraphItem;

use crate::flash::abc::avm2::instructions::ins_behavior::executing_name_resolution::{
    search_slot_name, slot_type_of,
};
use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};
use crate::flash::abc::avm2::instructions::set_type_ins::handle_result;

use crate::flash::abc::avm2::model::get_slot_avm2_item::GetSlotAvm2Item;
use crate::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
use crate::flash::abc::avm2::model::new_activation_avm2_item::NewActivationAvm2Item;
use crate::flash::abc::avm2::model::set_slot_avm2_item::SetSlotAvm2Item;
use crate::graph::graph_target_item::objects_value_equals;
use crate::graph::model::compoundable_binary_op::{binary_op_sides, is_compoundable_binary_op};

/// SetSlot instruction behavior (Java `SetSlotIns`,
/// implements `SetTypeIns`).
pub struct SetSlotIns;

impl InsBehavior for SetSlotIns {
    fn definition(&self) -> InstructionDefinition {
        instruction_set_at(SetSlot)
            .cloned()
            .unwrap_or_else(|| InstructionDefinition::unknown(SetSlot))
    }

    fn translate(&self, ctx: &mut InsTranslateCtx) {
        let slot_index = ctx.operand(0);
        ctx.stack.allow_swap(ctx.output);
        let value = ctx.pop_required();
        let obj_in_reg = ctx.pop_required();
        let obj_through = must_with_item(obj_in_reg, |item| item.get_through_register(obj_in_reg));
        // Java mutates the shared activation item's
        // slots map; the port's through-register clone
        // loses that persistence (documented deviation).
        if let Some(activation) = must_rc(obj_through).as_item::<NewActivationAvm2Item>() {
            let _ = activation;
        }
        handle_set_slot(ctx, slot_index, obj_in_reg, value);
    }

    fn stack_pop_count(
        &self,
        _ins: &Avm2Instruction,
        _abc: Option<&ash_abc_core::structured::Abc>,
    ) -> i32 {
        2
    }
}

/// Java `SetSlotIns.handleSetSlot`.
pub fn handle_set_slot(
    ctx: &mut InsTranslateCtx,
    slot_index: i32,
    obj_in_reg: ItemId,
    value: ItemId,
) {
    let value_rc = must_rc(value);
    let obj_no_reg = obj_in_reg;
    let mut obj = must_with_item(obj_in_reg, |item| item.get_through_register(obj_in_reg));
    let (slot_name, real_obj) = search_slot_name(ctx, slot_index, obj);
    if let Some(real_obj) = real_obj {
        obj = real_obj;
    }

    if let Some(slot_name_index) = slot_name
        && let Some(local_reg) = value_rc.as_item::<LocalRegAvm2Item>()
        && let Some(reg_name) = ctx
            .local_data
            .state
            .local_reg_names
            .get(&local_reg.reg_index)
    {
        let slot_name_string =
            ctx.local_data
                .shared
                .constants_avm2
                .as_ref()
                .map_or_else(String::new, |constants| {
                    constants.multiname_get_name(
                        slot_name_index,
                        &ctx.local_data.state.used_deobfuscations,
                        &ctx.local_data.state.fully_qualified_names,
                        true,
                        true,
                    )
                });
        if *reg_name == slot_name_string {
            // Register with same name to slot (upstream
            // early return: nothing is emitted).
            return;
        }
    }

    if fold_inc_dec_slot(ctx, obj, value, slot_index, slot_name, true) {
        return;
    }
    if fold_inc_dec_slot(ctx, obj, value, slot_index, slot_name, false) {
        return;
    }

    let slot_type = slot_type_of(ctx, slot_index, obj);

    let mut result = SetSlotAvm2Item::new(SetSlotAvm2ItemInputs {
        instruction: Some(ctx.ins_rc()),
        line_start_ins: ctx.line_start_instruction.clone(),
        scope: obj,
        slot_object: obj_no_reg,
        slot_index,
        slot_name_index: slot_name,
        value: Some(value),
        type_item: Some(slot_type),
    });

    let not_coerced = must_with_item(value, |item| item.get_not_coerced(value));
    if is_compoundable_binary_op(not_coerced)
        && !with_item(obj, GraphItem::has_side_effect).unwrap_or_default()
        && let Some((left, right, operator)) = binary_op_sides(not_coerced)
    {
        let left_nc = must_with_item(left, |item| item.get_not_coerced(left));
        if let Some(get_slot) = must_rc(left_nc).as_item::<GetSlotAvm2Item>()
            && objects_value_equals(
                obj,
                with_item(get_slot.scope, |item| {
                    item.get_through_duplicate(get_slot.scope)
                })
                .unwrap_or(get_slot.scope),
            )
            && slot_index == get_slot.slot_index
        {
            result.compound_value = Some(right);
            result.compound_operator = Some(operator);
        }
    }

    handle_result(HandleResultInputs {
        value,
        stack: ctx.stack,
        output: ctx.output,
        local_reg_types: ctx.local_reg_types,
        line_start: ctx.line_start_instruction.as_ref(),
        result: alloc_current(Box::new(result)),
        reg_id: -1,
        type_item: slot_type,
    });
}

mod fold_slot;
use crate::flash::abc::avm2::instructions::avm2_instructions::SetSlot;
use crate::flash::abc::avm2::instructions::instruction_set_at;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::alloc_current;
use crate::graph::item_arena::must_with_item;
use crate::graph::item_arena::with_item;
use crate::graph::unit_arena::must_rc;
use fold_slot::fold_inc_dec_slot;
