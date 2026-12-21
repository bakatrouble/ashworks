// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped InsBehavior bodies (call_ins, call_method_ins, call_prop_lex_ins) — .
//! Each inline module is the former per-class file; enum dispatch in `behavior`.

#![expect(
    clippy::expect_used,
    reason = "unit arena installed by translate entry points"
)]

pub mod call_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.executing.CallIns`.

    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::model::call_avm2_item::CallAvm2Item;
    use crate::flash::abc::avm2::model::get_property_avm2_item::GetPropertyAvm2Item;
    use crate::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
    use crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
    use crate::graph::graph_target_item::{GraphTargetItem, objects_value_equals};
    use crate::graph::model::duplicate_item::DuplicateItem;
    use crate::graph::model::duplicate_source_item::DuplicateSourceItem;
    use crate::graph::model::set_temporary_item::SetTemporaryItem;

    /// Call instruction behavior (Java `CallIns`).
    pub struct CallIns;

    impl InsBehavior for CallIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::Call,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::Call,
                )
            })
        }

        fn is_not_compile_time_supported(&self) -> bool {
            true
        }

        #[expect(
            clippy::too_many_lines,
            reason = "Java translate body ported as written"
        )]
        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let arg_count = ctx.checked_arg_count(ctx.operand(0));
            let mut args: Vec<Box<dyn GraphTargetItem>> = Vec::new();
            for _ in 0..arg_count.max(0) {
                let (item, _item_ir) = ctx.pop_entry_required();
                args.insert(0, crate::graph::item_arena::clone_id(item));
            }
            ctx.stack.allow_swap(ctx.output);
            let (mut receiver, _receiver_ir) = ctx.pop_entry_required();
            let (function, _function_ir) = ctx.pop_entry_required();

            // Java identity (`==`) checks between shared
            // items port as structural value equality
            // (documented clone deviation, as in getlocal).
            let gp_object = crate::graph::unit_arena::must_rc(function)
                .as_any()
                .downcast_ref::<GetPropertyAvm2Item>()
                .map(|gp| crate::graph::item_arena::clone_id(gp.object));
            if let Some(gp_object) = gp_object {
                if let Some(dup) = gp_object.as_any().downcast_ref::<DuplicateItem>() {
                    let dup_temp = dup.temp_index;
                    let dup_value = dup.base().value.map(crate::graph::item_arena::clone_id);
                    let receiver_through = crate::graph::item_arena::with_item(receiver, |item| {
                        item.get_through_duplicate(crate::graph::item_arena::alloc_current(
                            crate::graph::item_arena::clone_id(receiver),
                        ))
                    })
                    .expect("unit arena installed");
                    let mut new_object = None;
                    if let Some(dup_value) = &dup_value
                        && objects_value_equals(
                            dup_value.as_ref(),
                            &**crate::graph::unit_arena::must_rc(receiver_through),
                        )
                    {
                        new_object = Some(crate::graph::item_arena::clone_id(receiver_through));
                    }
                    if crate::graph::unit_arena::must_rc(receiver)
                        .as_any()
                        .downcast_ref::<DuplicateSourceItem>()
                        .is_some()
                    {
                        receiver = crate::graph::item_arena::with_item(receiver, |item| {
                            item.get_through_duplicate(receiver)
                        })
                        .expect("unit arena installed");
                    }
                    let tail_is_set_temp = {
                        {
                            {
                                ctx.output.last().is_some_and(|id| {
                                    crate::graph::item_arena::current_arena().is_some_and(|arena| {
                                        arena
                                            .borrow()
                                            .get(*id)
                                            .as_any()
                                            .downcast_ref::<SetTemporaryItem>()
                                            .is_some_and(|st| st.temp_index == dup_temp)
                                    })
                                })
                            }
                        }
                    };
                    if tail_is_set_temp {
                        ctx.output.pop();
                        ctx.stack.move_to_stack(ctx.output);
                    }
                    if let Some(new_object) = new_object {
                        let new_object_id = crate::graph::item_arena::alloc_current(new_object);
                        crate::graph::item_arena::with_item_mut(function, |item| {
                            if let Some(gp) =
                                item.as_any_mut().downcast_mut::<GetPropertyAvm2Item>()
                            {
                                gp.object = new_object_id;
                            }
                        });
                    }
                } else if let Some(set_local) =
                    gp_object.as_any().downcast_ref::<SetLocalAvm2Item>()
                {
                    let set_local_reg = set_local.reg_index;
                    let set_local_value = set_local
                        .base()
                        .value
                        .map(crate::graph::item_arena::clone_id);
                    let receiver_reg = crate::graph::unit_arena::must_rc(receiver)
                        .as_any()
                        .downcast_ref::<LocalRegAvm2Item>()
                        .map(|item| item.reg_index);
                    if receiver_reg == Some(set_local_reg)
                        && let Some(value) = set_local_value
                    {
                        // Java: getProperty.object =
                        // object.value (null when unset --
                        // the port keeps the object then).
                        let value_id = crate::graph::item_arena::alloc_current(value);
                        crate::graph::item_arena::with_item_mut(function, |item| {
                            if let Some(gp) =
                                item.as_any_mut().downcast_mut::<GetPropertyAvm2Item>()
                            {
                                gp.object = value_id;
                            }
                        });
                        receiver = value_id;
                    }
                }
            }

            ctx.stack.push_auto(
                crate::graph::item_arena::alloc_current(Box::new(CallAvm2Item::new(
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
                    crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(
                        receiver,
                    )),
                    crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(
                        function,
                    )),
                    crate::graph::item_arena::ids_from_boxes(args),
                ))),
                ctx.local_data,
                crate::ir::Dialect::As3,
            );
        }

        fn execute(
            &self,
            lda: &mut LocalDataArea,
            constants: &Avm2ConstantPool,
            ins: &Avm2Instruction,
        ) -> Result<bool, Avm2ExecutionException> {
            // Java CallIns.execute (:59-76): pop args, receiver
            // and function, push NotCompileTime.INSTANCE,
            // return true (NCT unification).
            let arg_count = ins.get_param_as_long(constants, 0);
            for _ in 0..arg_count.max(0) {
                lda.operand_stack.pop();
            }
            lda.operand_stack.pop();
            lda.operand_stack.pop();
            lda.operand_stack
                .push(crate::flash::ecma::not_compile_time::NotCompileTime::value());
            Ok(true)
        }

        fn stack_pop_count(
            &self,
            ins: &Avm2Instruction,
            _abc: Option<&ash_abc_core::structured::Abc>,
        ) -> i32 {
            ins.operands.first().copied().unwrap_or(0) + 2
        }

        fn stack_push_count(
            &self,
            _ins: &Avm2Instruction,
            _abc: Option<&ash_abc_core::structured::Abc>,
        ) -> i32 {
            1
        }
    }
}

pub mod call_method_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.executing.CallMethodIns`.

    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::executing_helpers::method_name_of;
    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::model::call_method_avm2_item::CallMethodAvm2Item;
    use crate::graph::graph_target_item::GraphTargetItem;

    /// CallMethod instruction behavior (Java `CallMethodIns`).
    pub struct CallMethodIns;

    impl InsBehavior for CallMethodIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::CallMethod,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::CallMethod,
                )
            })
        }

        fn is_not_compile_time_supported(&self) -> bool {
            true
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let method_index = ctx.operand(0);
            let arg_count = ctx.checked_arg_count(ctx.operand(1));
            let mut args: Vec<Box<dyn GraphTargetItem>> = Vec::new();
            let mut args_ir: Vec<crate::ir::ExprRef> = Vec::new();
            for _ in 0..arg_count.max(0) {
                let (item, item_ir) = ctx.pop_entry_required();
                args.insert(0, crate::graph::item_arena::clone_id(item));
                args_ir.insert(0, item_ir);
            }
            let (receiver, receiver_ir) = ctx.pop_entry_required();
            let method_name = method_name_of(ctx, method_index);
            let old_item = CallMethodAvm2Item::new(
                Some(ctx.ins_rc()),
                ctx.line_start_instruction.clone(),
                crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(
                    receiver,
                )),
                method_name.clone(),
                crate::graph::item_arena::ids_from_boxes(args),
            );
            let line = old_item.get_line();
            ctx.stack.push_ir(
                crate::graph::item_arena::alloc_current(Box::new(old_item)),
                crate::ir::Expr::at(
                    crate::ir::ExprKind::CallMethod {
                        receiver: receiver_ir,
                        method: std::rc::Rc::from(method_name.as_str()),
                        args: args_ir,
                    },
                    line,
                ),
            );
        }

        fn execute(
            &self,
            lda: &mut LocalDataArea,
            constants: &Avm2ConstantPool,
            ins: &Avm2Instruction,
        ) -> Result<bool, Avm2ExecutionException> {
            // Java pushes NotCompileTime.INSTANCE and returns
            // true (see CallIns.execute).
            let arg_count = ins.get_param_as_long(constants, 1);
            for _ in 0..arg_count.max(0) {
                lda.operand_stack.pop();
            }
            lda.operand_stack.pop();
            lda.operand_stack
                .push(crate::flash::ecma::not_compile_time::NotCompileTime::value());
            Ok(true)
        }

        fn stack_pop_count(
            &self,
            ins: &Avm2Instruction,
            _abc: Option<&ash_abc_core::structured::Abc>,
        ) -> i32 {
            ins.operands.get(1).copied().unwrap_or(0) + 1
        }

        fn stack_push_count(
            &self,
            _ins: &Avm2Instruction,
            _abc: Option<&ash_abc_core::structured::Abc>,
        ) -> i32 {
            1
        }
    }
}
