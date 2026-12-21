// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped InsBehavior bodies (set_super_ins, throw_ins, timestamp_ins) — .
//! Each inline module is the former per-class file; enum dispatch in `behavior`.

#![expect(
    clippy::expect_used,
    reason = "unit arena installed by translate entry points"
)]

pub mod set_super_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.SetSuperIns.java`.
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::instructions::ins_behavior::executing_helpers::multiname_stack_extra;
    use crate::flash::abc::avm2::instructions::ins_behavior::resolve_multiname_translate;
    use crate::flash::abc::avm2::instructions::other::get_property_ins::resolve_property_type;
    use crate::flash::abc::avm2::instructions::set_type_ins::handle_result;

    use crate::flash::abc::avm2::model::get_super_avm2_item::GetSuperAvm2Item;
    use crate::flash::abc::avm2::model::set_super_avm2_item::SetSuperAvm2Item;
    use crate::graph::graph_target_item::{GraphTargetItem, objects_value_equals};
    use crate::graph::model::compoundable_binary_op::binary_op_sides;

    /// SetSuper instruction behavior (Java `SetSuperIns`).
    pub struct SetSuperIns;

    impl InsBehavior for SetSuperIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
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
            let resolution =
                resolve_property_type(ctx, &**crate::graph::unit_arena::must_rc(obj), &multiname);

            let mut result = SetSuperAvm2Item::new(
                Some(ctx.ins_rc()),
                ctx.line_start_instruction.clone(),
                Some(crate::graph::item_arena::alloc_current(
                    crate::graph::item_arena::clone_id(value),
                )),
                crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(obj)),
                crate::graph::item_arena::alloc_current(Box::new(multiname.clone())),
                Some(crate::graph::item_arena::alloc_current(
                    resolution.type_item.clone_box(),
                )),
                Some(crate::graph::item_arena::alloc_current(
                    resolution.call_type.clone_box(),
                )),
                resolution.is_static,
            );

            let not_coerced = crate::graph::graph_target_item::target_base::not_coerced_no_dup_ref(
                &**crate::graph::unit_arena::must_rc(value),
            );
            if !crate::graph::item_arena::with_item(obj, |item| item.has_side_effect())
                .unwrap_or_default()
                && !multiname.has_side_effect()
                && let Some((left, right, operator)) = binary_op_sides(&**not_coerced)
            {
                let left_not_coerced =
                    left.get_not_coerced(crate::graph::item_arena::alloc_current(left.clone_box()));
                if let Some(get_super) = crate::graph::unit_arena::must_rc(left_not_coerced)
                    .as_any()
                    .downcast_ref::<GetSuperAvm2Item>()
                    && objects_value_equals(
                        &**crate::graph::unit_arena::must_rc(
                            crate::graph::item_arena::with_item(obj, |item| {
                                item.get_through_duplicate(crate::graph::item_arena::alloc_current(
                                    crate::graph::item_arena::clone_id(obj),
                                ))
                            })
                            .expect("unit arena installed"),
                        ),
                        &**crate::graph::unit_arena::must_rc(
                            crate::graph::item_arena::with_item(get_super.object, |item| {
                                item.get_through_duplicate(get_super.object)
                            })
                            .unwrap_or(get_super.object),
                        ),
                    )
                    && objects_value_equals(
                        &multiname,
                        &**crate::graph::unit_arena::must_rc(get_super.property_name),
                    )
                {
                    result.set_compound_value(Some(crate::graph::item_arena::alloc_current(right)));
                    result.set_compound_operator(Some(operator));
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
                crate::graph::item_arena::alloc_current(resolution.type_item),
            );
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

    use crate::flash::abc::avm2::model::throw_avm2_item::ThrowAvm2Item;

    /// Throw instruction behavior (Java `ThrowIns`).
    pub struct ThrowIns;

    impl InsBehavior for ThrowIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::Throw,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::Throw,
                )
            })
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
            ctx.stack.add_to_output(Box::new(ThrowAvm2Item::new(
                Some(ctx.ins_rc()),
                ctx.line_start_instruction.clone(),
                Some(crate::graph::item_arena::alloc_current(
                    crate::graph::item_arena::clone_id(value),
                )),
            )));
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

    use crate::flash::abc::avm2::instructions::ins_behavior::InsBehavior;

    /// TimestampIns instruction behavior (Java `TimestampIns`).
    pub struct TimestampIns;

    impl InsBehavior for TimestampIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::Timestamp,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::Timestamp,
                )
            })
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
