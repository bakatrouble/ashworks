// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped InsBehavior bodies (set_slot_ins) — .
//! Each inline module is the former per-class file; enum dispatch in `behavior`.

pub mod set_slot_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.SetSlotIns`
    //! (with `handleSetSlot`).

    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

    use crate::flash::abc::avm2::instructions::ins_behavior::executing_helpers::{
        search_slot_name, slot_type_of,
    };
    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};
    use crate::flash::abc::avm2::instructions::set_type_ins::{get_number_type, handle_result};

    use crate::flash::abc::avm2::model::decrement_avm2_item::DecrementAvm2Item;
    use crate::flash::abc::avm2::model::get_slot_avm2_item::GetSlotAvm2Item;
    use crate::flash::abc::avm2::model::increment_avm2_item::IncrementAvm2Item;
    use crate::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
    use crate::flash::abc::avm2::model::new_activation_avm2_item::NewActivationAvm2Item;
    use crate::flash::abc::avm2::model::operations::pre_decrement_avm2_item::PreDecrementAvm2Item;
    use crate::flash::abc::avm2::model::operations::pre_increment_avm2_item::PreIncrementAvm2Item;
    use crate::flash::abc::avm2::model::post_decrement_avm2_item::PostDecrementAvm2Item;
    use crate::flash::abc::avm2::model::post_increment_avm2_item::PostIncrementAvm2Item;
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
            let obj_through = obj_in_reg.get_through_register();
            // Java mutates the shared activation item's
            // slots map; the port's through-register clone
            // loses that persistence (documented deviation).
            if let Some(activation) = obj_through.as_any().downcast_ref::<NewActivationAvm2Item>() {
                let _ = activation;
            }
            handle_set_slot(ctx, slot_index, obj_in_reg.as_ref(), value);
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
        obj_in_reg: &dyn GraphTargetItem,
        value: Box<dyn GraphTargetItem>,
    ) {
        let obj_no_reg = obj_in_reg.clone_box();
        let mut obj = obj_in_reg.get_through_register();
        let (slot_name, real_obj) = search_slot_name(ctx, slot_index, obj.as_ref());
        if let Some(real_obj) = real_obj {
            obj = real_obj;
        }

        if let Some(slot_name_index) = slot_name
            && let Some(local_reg) = value.as_any().downcast_ref::<LocalRegAvm2Item>()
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
            obj.as_ref(),
            value.as_ref(),
            slot_index,
            slot_name,
            true,
        ) {
            return;
        }
        if fold_inc_dec_slot(
            ctx,
            obj.as_ref(),
            value.as_ref(),
            slot_index,
            slot_name,
            false,
        ) {
            return;
        }

        let slot_type = slot_type_of(ctx, slot_index, obj.as_ref());

        let mut result = SetSlotAvm2Item::new(
            Some(ctx.ins_rc()),
            ctx.line_start_instruction.clone(),
            crate::graph::item_arena::alloc_current(obj.clone_box()),
            crate::graph::item_arena::alloc_current(obj_no_reg),
            slot_index,
            slot_name,
            Some(crate::graph::item_arena::alloc_current(value.clone_box())),
            Some(crate::graph::item_arena::alloc_current(
                slot_type.clone_box(),
            )),
        );

        let not_coerced = value.get_not_coerced();
        if is_compoundable_binary_op(not_coerced.as_ref())
            && !obj.has_side_effect()
            && let Some((left, right, operator)) = binary_op_sides(not_coerced.as_ref())
        {
            let left_nc = left.get_not_coerced();
            if let Some(get_slot) = left_nc.as_any().downcast_ref::<GetSlotAvm2Item>()
                && objects_value_equals(
                    obj.as_ref(),
                    crate::graph::item_arena::with_item(get_slot.scope, |item| {
                        item.get_through_duplicate()
                    })
                    .unwrap_or_else(|| crate::graph::item_arena::clone_id(get_slot.scope))
                    .as_ref(),
                )
                && slot_index == get_slot.slot_index
            {
                result.compound_value = Some(crate::graph::item_arena::alloc_current(right));
                result.compound_operator = Some(operator);
            }
        }

        handle_result(
            std::rc::Rc::from(value),
            ctx.stack,
            ctx.output,
            ctx.local_reg_types,
            ctx.line_start_instruction.clone(),
            Box::new(result),
            -1,
            slot_type,
        );
    }

    #[expect(clippy::too_many_lines, reason = "Java fold locals and guard chain")]
    fn fold_inc_dec_slot(
        ctx: &mut InsTranslateCtx,
        obj: &dyn GraphTargetItem,
        value: &dyn GraphTargetItem,
        slot_index: i32,
        slot_name: Option<i32>,
        increment: bool,
    ) -> bool {
        let not_coerced = value.get_not_coerced();
        let through_dup = not_coerced.get_through_duplicate();
        let is_target = if increment {
            through_dup
                .as_any()
                .downcast_ref::<IncrementAvm2Item>()
                .is_some()
        } else {
            through_dup
                .as_any()
                .downcast_ref::<DecrementAvm2Item>()
                .is_some()
        };
        if !is_target {
            return false;
        }
        let Some(inner_value) = through_dup
            .base()
            .value
            .map(crate::graph::item_arena::clone_id)
        else {
            return false;
        };
        let inside = inner_value
            .get_through_register()
            .get_not_coerced()
            .get_through_duplicate();
        let Some(get_slot) = inside.as_any().downcast_ref::<GetSlotAvm2Item>() else {
            return false;
        };
        if get_slot.slot_index != slot_index || get_slot.slot_name_index != slot_name {
            return false;
        }
        let scope_ok = objects_value_equals(
            crate::graph::item_arena::with_item(get_slot.scope, |item| item.get_through_register())
                .unwrap_or_else(|| crate::graph::item_arena::clone_id(get_slot.scope))
                .as_ref(),
            obj.get_through_register().as_ref(),
        );
        if !scope_ok {
            return false;
        }
        let ins_rc = ctx.ins_rc();
        let line = ctx.line_start_instruction.clone();
        let number_type = get_number_type(value);
        ctx.stack.move_to_stack(ctx.output);
        if !ctx.stack.is_empty() {
            let top = ctx
                .stack
                .peek_rc()
                .map(|peek| peek.get_not_coerced().get_through_duplicate());
            if let Some(top) = top {
                if objects_value_equals(top.as_ref(), inside.as_ref()) {
                    let popped = ctx.stack.pop().unwrap_or_else(|| inside.clone_box());
                    let no_dup =
                        crate::graph::graph_target_item::target_base::not_coerced_no_dup_ref(value);
                    let dup_arg_rc = no_dup
                        .base()
                        .value
                        .and_then(crate::graph::item_arena::item_rc);
                    let dup_arg: &dyn GraphTargetItem =
                        dup_arg_rc.as_deref().map_or(value, |rc| &**rc);
                    crate::graph::graph_target_item::helpers::check_dup(
                        ctx.stack,
                        ctx.output,
                        popped.as_ref(),
                        dup_arg,
                    );
                    push_post(
                        ctx,
                        ins_rc,
                        line,
                        inside.clone_box(),
                        number_type,
                        increment,
                    );
                    return true;
                }
                let top_is_incdec = if increment {
                    top.as_any().downcast_ref::<IncrementAvm2Item>().is_some()
                } else {
                    top.as_any().downcast_ref::<DecrementAvm2Item>().is_some()
                };
                let top_inner = top.base().value.map(crate::graph::item_arena::clone_id);
                if top_is_incdec
                    && top_inner
                        .is_some_and(|inner| objects_value_equals(inner.as_ref(), inside.as_ref()))
                {
                    let popped = ctx.stack.pop().unwrap_or_else(|| inside.clone_box());
                    crate::graph::graph_target_item::helpers::check_dup(
                        ctx.stack,
                        ctx.output,
                        popped.as_ref(),
                        &**crate::graph::graph_target_item::target_base::not_coerced_no_dup_ref(
                            value,
                        ),
                    );
                    push_pre(
                        ctx,
                        ins_rc,
                        line,
                        inside.clone_box(),
                        number_type,
                        increment,
                    );
                    return true;
                }
            }
            add_post(
                ctx,
                ins_rc,
                line,
                inside.clone_box(),
                number_type,
                increment,
            );
            return true;
        }
        add_post(
            ctx,
            ins_rc,
            line,
            inside.clone_box(),
            number_type,
            increment,
        );
        true
    }

    fn push_post(
        ctx: &mut InsTranslateCtx,
        ins: std::rc::Rc<Avm2Instruction>,
        line: Option<std::rc::Rc<Avm2Instruction>>,
        inside: Box<dyn GraphTargetItem>,
        number_type: Box<dyn GraphTargetItem>,
        increment: bool,
    ) {
        if increment {
            ctx.stack.push(Box::new(PostIncrementAvm2Item::new(
                Some(ins),
                line,
                crate::graph::item_arena::alloc_current(inside),
                Some(crate::graph::item_arena::alloc_current(number_type)),
            )));
        } else {
            ctx.stack.push(Box::new(PostDecrementAvm2Item::new(
                Some(ins),
                line,
                crate::graph::item_arena::alloc_current(inside),
                Some(crate::graph::item_arena::alloc_current(number_type)),
            )));
        }
    }

    fn push_pre(
        ctx: &mut InsTranslateCtx,
        ins: std::rc::Rc<Avm2Instruction>,
        line: Option<std::rc::Rc<Avm2Instruction>>,
        inside: Box<dyn GraphTargetItem>,
        number_type: Box<dyn GraphTargetItem>,
        increment: bool,
    ) {
        if increment {
            ctx.stack.push(Box::new(PreIncrementAvm2Item::new(
                Some(ins),
                line,
                crate::graph::item_arena::alloc_current(inside),
                Some(crate::graph::item_arena::alloc_current(number_type)),
            )));
        } else {
            ctx.stack.push(Box::new(PreDecrementAvm2Item::new(
                Some(ins),
                line,
                crate::graph::item_arena::alloc_current(inside),
                Some(crate::graph::item_arena::alloc_current(number_type)),
            )));
        }
    }

    fn add_post(
        ctx: &mut InsTranslateCtx,
        ins: std::rc::Rc<Avm2Instruction>,
        line: Option<std::rc::Rc<Avm2Instruction>>,
        inside: Box<dyn GraphTargetItem>,
        number_type: Box<dyn GraphTargetItem>,
        increment: bool,
    ) {
        if increment {
            ctx.stack.add_to_output(Box::new(PostIncrementAvm2Item::new(
                Some(ins),
                line,
                crate::graph::item_arena::alloc_current(inside),
                Some(crate::graph::item_arena::alloc_current(number_type)),
            )));
        } else {
            ctx.stack.add_to_output(Box::new(PostDecrementAvm2Item::new(
                Some(ins),
                line,
                crate::graph::item_arena::alloc_current(inside),
                Some(crate::graph::item_arena::alloc_current(number_type)),
            )));
        }
    }
}
