// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped InsBehavior bodies (get_local_ins, inc_local_i_ins, inc_local_ins, kill_ins, set_local0_ins, set_local1_ins) — .
//! Each inline module is the former per-class file; enum dispatch in `behavior`.

pub mod get_local_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.localregs.GetLocalIns`
    //! (behavior core; translate lands with
    //! `GetLocalTypeIns` — see that module).

    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

    use crate::flash::abc::avm2::instructions::localregs::get_local_type_ins::GetLocalTypeIns;

    /// GetLocalIns instruction behavior (Java `GetLocalIns`).
    pub struct GetLocalIns;

    impl InsBehavior for GetLocalIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::GetLocal,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::GetLocal,
                )
            })
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            crate::flash::abc::avm2::instructions::localregs::get_local_type_ins::translate::translate_get_local(ctx, self.register_id(&ctx.ins));
        }
    }

    impl GetLocalTypeIns for GetLocalIns {
        fn register_id(&self, ins: &Avm2Instruction) -> i32 {
            ins.operands.first().copied().unwrap_or(0)
        }
    }
}

pub mod inc_local_i_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.localregs.IncLocalIIns`.

    use crate::flash::EcmaValue;
    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::model::inc_local_avm2_item::IncLocalAvm2Item;
    use crate::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
    use crate::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
    use crate::flash::abc::avm2::model::operations::add_avm2_item::AddAvm2Item;
    use crate::flash::abc::avm2::model::post_increment_avm2_item::PostIncrementAvm2Item;
    use crate::graph::graph_target_item::GraphTargetItem;
    use crate::graph::type_item::TypeItem;

    /// IncLocalI instruction behavior (Java `IncLocalIIns`).
    pub struct IncLocalIIns;

    impl InsBehavior for IncLocalIIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::IncLocalI,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::IncLocalI,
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
                    crate::graph::item_arena::alloc_current(Box::new(PostIncrementAvm2Item::new(
                        Some(ctx.ins_rc()),
                        ctx.line_start_instruction.clone(),
                        crate::graph::item_arena::alloc_current(
                            crate::graph::item_arena::clone_id(top),
                        ),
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
                ctx.stack.add_to_output(Box::new(IncLocalAvm2Item::new(
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
                    reg_id,
                    Some(crate::graph::item_arena::alloc_current(Box::new(
                        TypeItem::int(),
                    ))),
                )));
            }
            if let Some(current) = ctx.local_regs.get(&reg_id).cloned() {
                let updated = Box::new(AddAvm2Item::new(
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
            let updated = EcmaValue::Number(f64::from(value.to_int32().wrapping_add(1)));
            lda.local_registers.insert(loc_reg_index, updated);
            Ok(true)
        }
    }
}

pub mod inc_local_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.localregs.IncLocalIns`.
    //! Upstream `execute` subtracts 1 for increment —\n//! preserved as written.

    use crate::flash::EcmaValue;
    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::model::inc_local_avm2_item::IncLocalAvm2Item;
    use crate::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
    use crate::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
    use crate::flash::abc::avm2::model::operations::add_avm2_item::AddAvm2Item;
    use crate::flash::abc::avm2::model::post_increment_avm2_item::PostIncrementAvm2Item;
    use crate::graph::graph_target_item::GraphTargetItem;
    use crate::graph::type_item::TypeItem;

    /// IncLocal instruction behavior (Java `IncLocalIns`).
    pub struct IncLocalIns;

    impl InsBehavior for IncLocalIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::IncLocal,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::IncLocal,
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
                    crate::graph::item_arena::alloc_current(Box::new(PostIncrementAvm2Item::new(
                        Some(ctx.ins_rc()),
                        ctx.line_start_instruction.clone(),
                        crate::graph::item_arena::alloc_current(
                            crate::graph::item_arena::clone_id(top),
                        ),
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
                ctx.stack.add_to_output(Box::new(IncLocalAvm2Item::new(
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
                    reg_id,
                    Some(crate::graph::item_arena::alloc_current(Box::new(
                        TypeItem::number(),
                    ))),
                )));
            }
            if let Some(current) = ctx.local_regs.get(&reg_id).cloned() {
                let updated = Box::new(AddAvm2Item::new(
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

pub mod kill_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.localregs.KillIns`
    //! (translate is an empty override upstream).

    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    /// Kill instruction behavior (Java `KillIns`).
    pub struct KillIns;

    impl InsBehavior for KillIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::Kill,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::Kill,
                )
            })
        }

        fn translate(&self, _ctx: &mut InsTranslateCtx) {
            // kill local register (no-op upstream)
        }
    }
}

pub mod set_local0_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.localregs.SetLocal0Ins`
    //! (behavior core; translate lands with
    //! `SetLocalTypeIns` — see that module).

    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

    use crate::flash::abc::avm2::instructions::localregs::set_local_type_ins::SetLocalTypeIns;

    /// SetLocal0Ins instruction behavior (Java `SetLocal0Ins`).
    pub struct SetLocal0Ins;

    impl InsBehavior for SetLocal0Ins {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::SetLocal0,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::SetLocal0,
                )
            })
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            crate::flash::abc::avm2::instructions::localregs::set_local_type_ins::translate::translate_set_local(ctx, self.register_id(&ctx.ins));
        }
    }

    impl SetLocalTypeIns for SetLocal0Ins {
        fn register_id(&self, _ins: &Avm2Instruction) -> i32 {
            0
        }
    }
}

pub mod set_local1_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.localregs.SetLocal1Ins`
    //! (behavior core; translate lands with
    //! `SetLocalTypeIns` — see that module).

    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

    use crate::flash::abc::avm2::instructions::localregs::set_local_type_ins::SetLocalTypeIns;

    /// SetLocal1Ins instruction behavior (Java `SetLocal1Ins`).
    pub struct SetLocal1Ins;

    impl InsBehavior for SetLocal1Ins {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::SetLocal1,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::SetLocal1,
                )
            })
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            crate::flash::abc::avm2::instructions::localregs::set_local_type_ins::translate::translate_set_local(ctx, self.register_id(&ctx.ins));
        }
    }

    impl SetLocalTypeIns for SetLocal1Ins {
        fn register_id(&self, _ins: &Avm2Instruction) -> i32 {
            1
        }
    }
}
