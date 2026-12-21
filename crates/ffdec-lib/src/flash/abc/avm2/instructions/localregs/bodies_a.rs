// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped InsBehavior bodies (dec_local_i_ins, dec_local_ins, get_local0_ins, get_local1_ins, get_local2_ins, get_local3_ins) — .
//! Each inline module is the former per-class file; enum dispatch in `behavior`.

pub mod dec_local_i_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.localregs.DecLocalIIns`.

    use crate::flash::EcmaValue;
    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::model::dec_local_avm2_item::DecLocalAvm2Item;
    use crate::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
    use crate::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
    use crate::flash::abc::avm2::model::operations::subtract_avm2_item::SubtractAvm2Item;
    use crate::flash::abc::avm2::model::post_decrement_avm2_item::PostDecrementAvm2Item;
    use crate::graph::graph_target_item::GraphTargetItem;
    use crate::graph::type_item::TypeItem;

    /// DecLocalI instruction behavior (Java `DecLocalIIns`).
    pub struct DecLocalIIns;

    impl InsBehavior for DecLocalIIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::DecLocalI,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::DecLocalI,
                )
            })
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let reg_id = ctx.operand(0);
            let mut is_post = false;
            if !ctx.stack.is_empty()
                && let Some(top_reg) = ctx
                    .stack
                    .peek_rc()
                    .as_ref()
                    .and_then(|item| item.as_any().downcast_ref::<LocalRegAvm2Item>())
                    .map(|item| item.reg_index)
                && top_reg == reg_id
            {
                let (top, _top_ir) = ctx.pop_entry_required();
                ctx.stack.push_auto(
                    crate::graph::item_arena::alloc_current(Box::new(PostDecrementAvm2Item::new(
                        Some(ctx.ins_rc()),
                        ctx.line_start_instruction.clone(),
                        crate::graph::item_arena::alloc_current(top),
                        Some(crate::graph::item_arena::alloc_current(Box::new(
                            TypeItem::int(),
                        ))),
                    ))),
                    ctx.local_data,
                    crate::ir::Dialect::As3,
                );
                is_post = true;
            }
            if !is_post {
                ctx.stack.add_to_output(Box::new(DecLocalAvm2Item::new(
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
                    reg_id,
                    Some(crate::graph::item_arena::alloc_current(Box::new(
                        TypeItem::int(),
                    ))),
                )));
            }
            if let Some(current) = ctx.local_regs.get(&reg_id).cloned() {
                let updated = Box::new(SubtractAvm2Item::new(
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
                    crate::graph::item_arena::alloc_current(Box::new(
                        crate::graph::model::shared_item::SharedItem::new(current),
                    )),
                    crate::graph::item_arena::alloc_current(Box::new(IntegerValueAvm2Item::new(
                        Some(ctx.ins_rc()),
                        ctx.line_start_instruction.clone(),
                        1,
                    ))),
                )) as Box<dyn GraphTargetItem>;
                ctx.local_regs.insert(reg_id, std::rc::Rc::from(updated));
            }
            *ctx.local_reg_assignment_ips.entry(reg_id).or_insert(0) += 1;
        }

        fn execute(
            &self,
            lda: &mut LocalDataArea,
            _constants: &Avm2ConstantPool,
            ins: &Avm2Instruction,
        ) -> Result<bool, Avm2ExecutionException> {
            let loc_reg_index = ins.operands.first().copied().unwrap_or(0);
            // Java reads a missing register as null (toNumber 0).
            let value = lda
                .local_registers
                .get(&loc_reg_index)
                .cloned()
                .unwrap_or(EcmaValue::Null);
            let updated = EcmaValue::Number(f64::from(value.to_int32().wrapping_sub(1)));
            lda.local_registers.insert(loc_reg_index, updated);
            Ok(true)
        }
    }
}

pub mod dec_local_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.localregs.DecLocalIns`.

    use crate::flash::EcmaValue;
    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::model::dec_local_avm2_item::DecLocalAvm2Item;
    use crate::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
    use crate::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
    use crate::flash::abc::avm2::model::operations::subtract_avm2_item::SubtractAvm2Item;
    use crate::flash::abc::avm2::model::post_decrement_avm2_item::PostDecrementAvm2Item;
    use crate::graph::graph_target_item::GraphTargetItem;
    use crate::graph::type_item::TypeItem;

    /// DecLocal instruction behavior (Java `DecLocalIns`).
    pub struct DecLocalIns;

    impl InsBehavior for DecLocalIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::DecLocal,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::DecLocal,
                )
            })
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let reg_id = ctx.operand(0);
            let mut is_post = false;
            if !ctx.stack.is_empty()
                && let Some(top_reg) = ctx
                    .stack
                    .peek_rc()
                    .as_ref()
                    .and_then(|item| item.as_any().downcast_ref::<LocalRegAvm2Item>())
                    .map(|item| item.reg_index)
                && top_reg == reg_id
            {
                let (top, _top_ir) = ctx.pop_entry_required();
                ctx.stack.push_auto(
                    crate::graph::item_arena::alloc_current(Box::new(PostDecrementAvm2Item::new(
                        Some(ctx.ins_rc()),
                        ctx.line_start_instruction.clone(),
                        crate::graph::item_arena::alloc_current(top),
                        Some(crate::graph::item_arena::alloc_current(Box::new(
                            TypeItem::number(),
                        ))),
                    ))),
                    ctx.local_data,
                    crate::ir::Dialect::As3,
                );
                is_post = true;
            }
            if !is_post {
                ctx.stack.add_to_output(Box::new(DecLocalAvm2Item::new(
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
                    reg_id,
                    Some(crate::graph::item_arena::alloc_current(Box::new(
                        TypeItem::number(),
                    ))),
                )));
            }
            if let Some(current) = ctx.local_regs.get(&reg_id).cloned() {
                let updated = Box::new(SubtractAvm2Item::new(
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
                    crate::graph::item_arena::alloc_current(Box::new(
                        crate::graph::model::shared_item::SharedItem::new(current),
                    )),
                    crate::graph::item_arena::alloc_current(Box::new(IntegerValueAvm2Item::new(
                        Some(ctx.ins_rc()),
                        ctx.line_start_instruction.clone(),
                        1,
                    ))),
                )) as Box<dyn GraphTargetItem>;
                ctx.local_regs.insert(reg_id, std::rc::Rc::from(updated));
            }
            *ctx.local_reg_assignment_ips.entry(reg_id).or_insert(0) += 1;
        }

        fn execute(
            &self,
            lda: &mut LocalDataArea,
            _constants: &Avm2ConstantPool,
            ins: &Avm2Instruction,
        ) -> Result<bool, Avm2ExecutionException> {
            let loc_reg_index = ins.operands.first().copied().unwrap_or(0);
            // Java reads a missing register as null (toNumber 0).
            let value = lda
                .local_registers
                .get(&loc_reg_index)
                .cloned()
                .unwrap_or(EcmaValue::Null);
            let updated = EcmaValue::Number(value.to_number() - 1.0);
            lda.local_registers.insert(loc_reg_index, updated);
            Ok(true)
        }
    }
}

pub mod get_local0_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.localregs.GetLocal0Ins`
    //! (behavior core; translate lands with
    //! `GetLocalTypeIns` — see that module).

    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

    use crate::flash::abc::avm2::instructions::localregs::get_local_type_ins::GetLocalTypeIns;

    /// GetLocal0Ins instruction behavior (Java `GetLocal0Ins`).
    pub struct GetLocal0Ins;

    impl InsBehavior for GetLocal0Ins {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::GetLocal0,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::GetLocal0,
                )
            })
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            crate::flash::abc::avm2::instructions::localregs::get_local_type_ins::translate::translate_get_local(ctx, self.register_id(&ctx.ins));
        }
    }

    impl GetLocalTypeIns for GetLocal0Ins {
        fn register_id(&self, _ins: &Avm2Instruction) -> i32 {
            0
        }
    }
}

pub mod get_local1_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.localregs.GetLocal1Ins`
    //! (behavior core; translate lands with
    //! `GetLocalTypeIns` — see that module).

    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

    use crate::flash::abc::avm2::instructions::localregs::get_local_type_ins::GetLocalTypeIns;

    /// GetLocal1Ins instruction behavior (Java `GetLocal1Ins`).
    pub struct GetLocal1Ins;

    impl InsBehavior for GetLocal1Ins {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::GetLocal1,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::GetLocal1,
                )
            })
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            crate::flash::abc::avm2::instructions::localregs::get_local_type_ins::translate::translate_get_local(ctx, self.register_id(&ctx.ins));
        }
    }

    impl GetLocalTypeIns for GetLocal1Ins {
        fn register_id(&self, _ins: &Avm2Instruction) -> i32 {
            1
        }
    }
}

pub mod get_local2_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.localregs.GetLocal2Ins`
    //! (behavior core; translate lands with
    //! `GetLocalTypeIns` — see that module).

    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

    use crate::flash::abc::avm2::instructions::localregs::get_local_type_ins::GetLocalTypeIns;

    /// GetLocal2Ins instruction behavior (Java `GetLocal2Ins`).
    pub struct GetLocal2Ins;

    impl InsBehavior for GetLocal2Ins {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::GetLocal2,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::GetLocal2,
                )
            })
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            crate::flash::abc::avm2::instructions::localregs::get_local_type_ins::translate::translate_get_local(ctx, self.register_id(&ctx.ins));
        }
    }

    impl GetLocalTypeIns for GetLocal2Ins {
        fn register_id(&self, _ins: &Avm2Instruction) -> i32 {
            2
        }
    }
}

pub mod get_local3_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.localregs.GetLocal3Ins`
    //! (behavior core; translate lands with
    //! `GetLocalTypeIns` — see that module).

    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

    use crate::flash::abc::avm2::instructions::localregs::get_local_type_ins::GetLocalTypeIns;

    /// GetLocal3Ins instruction behavior (Java `GetLocal3Ins`).
    pub struct GetLocal3Ins;

    impl InsBehavior for GetLocal3Ins {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::GetLocal3,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::GetLocal3,
                )
            })
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            crate::flash::abc::avm2::instructions::localregs::get_local_type_ins::translate::translate_get_local(ctx, self.register_id(&ctx.ins));
        }
    }

    impl GetLocalTypeIns for GetLocal3Ins {
        fn register_id(&self, _ins: &Avm2Instruction) -> i32 {
            3
        }
    }
}
