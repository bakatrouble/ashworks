// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped InsBehavior bodies (set_super_ins, throw_ins, timestamp_ins) — .
//! Each inline module is the former per-class file; enum dispatch in `behavior`.

pub mod set_super_ins {
    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.SetSuperIns.java`.
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::graph::item_arena::must_with_item;

    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::instructions::ins_behavior::executing_helpers::multiname_stack_extra;
    use crate::flash::abc::avm2::instructions::ins_behavior::resolve_multiname_translate;
    use crate::flash::abc::avm2::instructions::other::get_property_ins::resolve_property_type;
    use crate::flash::abc::avm2::instructions::set_type_ins::{HandleResultArgs, handle_result};

    use crate::flash::abc::avm2::instructions::avm2_instructions::SetSuper;
    use crate::flash::abc::avm2::instructions::instruction_set_at;
    use crate::flash::abc::avm2::model::get_super_avm2_item::GetSuperAvm2Item;
    use crate::flash::abc::avm2::model::set_super_avm2_item::{
        SetSuperAvm2Item, SetSuperAvm2ItemArgs,
    };
    use crate::graph::graph_target_item::helpers::not_coerced_no_dup_id;
    use crate::graph::graph_target_item::{GraphTargetItem, objects_value_equals};
    use crate::graph::item_arena::alloc_current;
    use crate::graph::item_arena::with_item;
    use crate::graph::model::compoundable_binary_op::binary_op_sides;
    use crate::graph::unit_arena::must_rc;

    /// SetSuper instruction behavior (Java `SetSuperIns`).
    pub struct SetSuperIns;

    impl InsBehavior for SetSuperIns {
        fn definition(&self) -> InstructionDefinition {
            instruction_set_at(SetSuper)
                .cloned()
                .unwrap_or_else(|| InstructionDefinition::unknown(SetSuper))
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            ctx.stack.allow_swap(ctx.output);
            let multiname_index = ctx.operand(0);
            let value = ctx.pop_required();
            let multiname = resolve_multiname_translate(ctx, true, multiname_index);
            let obj = ctx.pop_required();
            let resolution = resolve_property_type(ctx, obj, &multiname);

            let mut result = SetSuperAvm2Item::new(SetSuperAvm2ItemArgs {
                instruction: Some(ctx.ins_rc()),
                line_start_ins: ctx.line_start_instruction.clone(),
                value: Some(value),
                object: obj,
                property_name: alloc_current(Box::new(multiname.arena_copy())),
                type_item: Some(resolution.type_item),
                call_type: Some(resolution.call_type),
                is_static: resolution.is_static,
            });

            let not_coerced_id = not_coerced_no_dup_id(value);
            if !with_item(obj, |item| item.has_side_effect()).unwrap_or_default()
                && !multiname.has_side_effect()
                && let Some((left, right, operator)) = binary_op_sides(not_coerced_id)
            {
                let left_not_coerced = must_with_item(left, |item| item.get_not_coerced(left));
                if let Some(get_super) = must_rc(left_not_coerced)
                    .as_any()
                    .downcast_ref::<GetSuperAvm2Item>()
                    && objects_value_equals(
                        must_with_item(obj, |item| item.get_through_duplicate(obj)),
                        with_item(get_super.object, |item| {
                            item.get_through_duplicate(get_super.object)
                        })
                        .unwrap_or(get_super.object),
                    )
                    && objects_value_equals(
                        alloc_current(Box::new(multiname.arena_copy())),
                        get_super.property_name,
                    )
                {
                    result.set_compound_value(Some(right));
                    result.set_compound_operator(Some(operator));
                }
            }

            handle_result(HandleResultArgs {
                value,
                stack: ctx.stack,
                output: ctx.output,
                local_reg_types: ctx.local_reg_types,
                line_start: ctx.line_start_instruction.as_ref(),
                result: alloc_current(Box::new(result)),
                reg_id: -1,
                type_item: resolution.type_item,
            });
        }

        fn stack_pop_count(
            &self,
            ins: &Avm2Instruction,
            abc: Option<&ash_abc_core::structured::Abc>,
        ) -> i32 {
            let multiname_index = ins.operands.first().copied().unwrap_or(0);
            2 + multiname_stack_extra(abc, multiname_index)
        }
    }
}

pub mod throw_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.ThrowIns.java`.
    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::instructions::ins_behavior::pop_operand;

    use crate::flash::abc::avm2::instructions::avm2_instructions::Throw;
    use crate::flash::abc::avm2::instructions::instruction_set_at;
    use crate::flash::abc::avm2::model::throw_avm2_item::ThrowAvm2Item;
    use crate::graph::item_arena::alloc_current;

    /// Throw instruction behavior (Java `ThrowIns`).
    pub struct ThrowIns;

    impl InsBehavior for ThrowIns {
        fn definition(&self) -> InstructionDefinition {
            instruction_set_at(Throw)
                .cloned()
                .unwrap_or_else(|| InstructionDefinition::unknown(Throw))
        }

        fn execute(
            &self,
            lda: &mut LocalDataArea,
            _constants: &Avm2ConstantPool,
            _ins: &Avm2Instruction,
        ) -> Result<bool, Avm2ExecutionException> {
            let message = pop_operand(lda).to_string_value();
            Err(Avm2ExecutionException::new(message))
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let value = ctx.pop_required();
            ctx.stack
                .add_to_output(alloc_current(Box::new(ThrowAvm2Item::new(
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
                    Some(value),
                ))));
        }

        fn stack_pop_count(
            &self,
            _ins: &Avm2Instruction,
            _abc: Option<&ash_abc_core::structured::Abc>,
        ) -> i32 {
            1
        }

        fn is_exit_instruction(&self) -> bool {
            true
        }
    }
}

pub mod timestamp_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.TimestampIns.java`.
    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::avm2_instructions::Timestamp;
    use crate::flash::abc::avm2::instructions::ins_behavior::InsBehavior;
    use crate::flash::abc::avm2::instructions::instruction_set_at;

    /// TimestampIns instruction behavior (Java `TimestampIns`).
    pub struct TimestampIns;

    impl InsBehavior for TimestampIns {
        fn definition(&self) -> InstructionDefinition {
            instruction_set_at(Timestamp)
                .cloned()
                .unwrap_or_else(|| InstructionDefinition::unknown(Timestamp))
        }

        fn execute(
            &self,
            _lda: &mut LocalDataArea,
            _constants: &Avm2ConstantPool,
            _ins: &Avm2Instruction,
        ) -> Result<bool, Avm2ExecutionException> {
            // Java: do nothing / no-op, return true.
            Ok(true)
        }
    }
}
