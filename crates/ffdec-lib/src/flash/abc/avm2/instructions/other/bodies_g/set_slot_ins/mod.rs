// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.SetSlotIns`
//! (with `handleSetSlot`).

#![expect(
    clippy::expect_used,
    reason = "unit arena installed by translate entry points"
)]

use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

use crate::flash::abc::avm2::instructions::ins_behavior::executing_helpers::{
    search_slot_name, slot_type_of,
};
use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};
use crate::flash::abc::avm2::instructions::set_type_ins::handle_result;

use crate::flash::abc::avm2::model::get_slot_avm2_item::GetSlotAvm2Item;
use crate::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
use crate::flash::abc::avm2::model::new_activation_avm2_item::NewActivationAvm2Item;
use crate::flash::abc::avm2::model::set_slot_avm2_item::SetSlotAvm2Item;
use crate::graph::graph_target_item::{GraphTargetItem, objects_value_equals};
use crate::graph::model::compoundable_binary_op::{binary_op_sides, is_compoundable_binary_op};

/// SetSlot instruction behavior (Java `SetSlotIns`,
/// implements `SetTypeIns`).
pub struct SetSlotIns;

impl InsBehavior for SetSlotIns {
    fn definition(&self) -> InstructionDefinition {
        crate::flash::abc::avm2::instructions::instruction_set_at(
            crate::flash::abc::avm2::instructions::avm2_instructions::SetSlot,
        )
        .cloned()
        .unwrap_or_else(|| {
            InstructionDefinition::unknown(
                crate::flash::abc::avm2::instructions::avm2_instructions::SetSlot,
            )
        })
    }

    fn translate(&self, ctx: &mut InsTranslateCtx) {
        let slot_index = ctx.operand(0);
        ctx.stack.allow_swap(ctx.output);
        let value = ctx.pop_required();
        let obj_in_reg = ctx.pop_required();
        let obj_through = crate::graph::item_arena::with_item(obj_in_reg, |item| {
            item.get_through_register(crate::graph::item_arena::alloc_current(
                crate::graph::item_arena::clone_id(obj_in_reg),
            ))
        })
        .expect("unit arena installed");
        // Java mutates the shared activation item's
        // slots map; the port's through-register clone
        // loses that persistence (documented deviation).
        if let Some(activation) = crate::graph::unit_arena::must_rc(obj_through)
            .as_any()
            .downcast_ref::<NewActivationAvm2Item>()
        {
            let _ = activation;
        }
        handle_set_slot(
            ctx,
            slot_index,
            &**crate::graph::unit_arena::must_rc(obj_in_reg),
            value,
        );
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
#[expect(clippy::too_many_lines, reason = "faithful port of the Java handler")]
pub fn handle_set_slot(
    ctx: &mut InsTranslateCtx,
    slot_index: i32,
    obj_in_reg: &dyn GraphTargetItem,
    value: crate::graph::item_arena::ItemId,
) {
    let value_rc = crate::graph::unit_arena::must_rc(value);
    let obj_no_reg = obj_in_reg.clone_box();
    let mut obj = obj_in_reg.get_through_register(crate::graph::item_arena::alloc_current(
        obj_in_reg.clone_box(),
    ));
    let (slot_name, real_obj) =
        search_slot_name(ctx, slot_index, &**crate::graph::unit_arena::must_rc(obj));
    if let Some(real_obj) = real_obj {
        obj = crate::graph::item_arena::alloc_current(real_obj);
    }

    if let Some(slot_name_index) = slot_name
        && let Some(local_reg) = value_rc.as_any().downcast_ref::<LocalRegAvm2Item>()
        && let Some(reg_name) = ctx.local_data.local_reg_names.get(&local_reg.reg_index)
    {
        let slot_name_string =
            ctx.local_data
                .constants_avm2
                .as_ref()
                .map_or_else(String::new, |constants| {
                    constants.multiname_get_name(
                        slot_name_index,
                        &ctx.local_data.used_deobfuscations,
                        &ctx.local_data.fully_qualified_names,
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

    if fold_inc_dec_slot(
        ctx,
        &**crate::graph::unit_arena::must_rc(obj),
        &**crate::graph::unit_arena::must_rc(value),
        slot_index,
        slot_name,
        true,
    ) {
        return;
    }
    if fold_inc_dec_slot(
        ctx,
        &**crate::graph::unit_arena::must_rc(obj),
        &**crate::graph::unit_arena::must_rc(value),
        slot_index,
        slot_name,
        false,
    ) {
        return;
    }

    let slot_type = slot_type_of(ctx, slot_index, &**crate::graph::unit_arena::must_rc(obj));

    let mut result = SetSlotAvm2Item::new(
        Some(ctx.ins_rc()),
        ctx.line_start_instruction.clone(),
        crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(obj)),
        crate::graph::item_arena::alloc_current(obj_no_reg),
        slot_index,
        slot_name,
        Some(value),
        Some(crate::graph::item_arena::alloc_current(
            slot_type.clone_box(),
        )),
    );

    let not_coerced =
        crate::graph::item_arena::with_item(value, |item| item.get_not_coerced(value))
            .expect("unit arena installed");
    if is_compoundable_binary_op(&**crate::graph::unit_arena::must_rc(not_coerced))
        && !crate::graph::item_arena::with_item(obj, |item| item.has_side_effect())
            .unwrap_or_default()
        && let Some((left, right, operator)) =
            binary_op_sides(&**crate::graph::unit_arena::must_rc(not_coerced))
    {
        let left_nc =
            left.get_not_coerced(crate::graph::item_arena::alloc_current(left.clone_box()));
        if let Some(get_slot) = crate::graph::unit_arena::must_rc(left_nc)
            .as_any()
            .downcast_ref::<GetSlotAvm2Item>()
            && objects_value_equals(
                &**crate::graph::unit_arena::must_rc(obj),
                &**crate::graph::unit_arena::must_rc(
                    crate::graph::item_arena::with_item(get_slot.scope, |item| {
                        item.get_through_duplicate(get_slot.scope)
                    })
                    .unwrap_or(get_slot.scope),
                ),
            )
            && slot_index == get_slot.slot_index
        {
            result.compound_value = Some(crate::graph::item_arena::alloc_current(right));
            result.compound_operator = Some(operator);
        }
    }

    handle_result(
        value,
        ctx.stack,
        ctx.output,
        ctx.local_reg_types,
        ctx.line_start_instruction.clone(),
        crate::graph::item_arena::alloc_current(Box::new(result)),
        -1,
        crate::graph::item_arena::alloc_current(slot_type),
    );
}

mod fold_slot;
use fold_slot::fold_inc_dec_slot;
