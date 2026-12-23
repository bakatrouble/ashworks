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

    use crate::flash::abc::avm2::instructions::avm2_instructions::GetLocal;
    use crate::flash::abc::avm2::instructions::instruction_set_at;
    use crate::flash::abc::avm2::instructions::localregs::get_local_type_ins::GetLocalTypeIns;
    use crate::flash::abc::avm2::instructions::localregs::get_local_type_ins::translate::translate_get_local;

    /// GetLocalIns instruction behavior (Java `GetLocalIns`).
    pub struct GetLocalIns;

    impl InsBehavior for GetLocalIns {
        fn definition(&self) -> InstructionDefinition {
            instruction_set_at(GetLocal)
                .cloned()
                .unwrap_or_else(|| InstructionDefinition::unknown(GetLocal))
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            translate_get_local(ctx, self.register_id(&ctx.ins));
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

    use crate::flash::abc::avm2::instructions::avm2_instructions::IncLocalI;
    use crate::flash::abc::avm2::instructions::instruction_set_at;
    use crate::flash::abc::avm2::model::inc_local_avm2_item::IncLocalAvm2Item;
    use crate::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
    use crate::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
    use crate::flash::abc::avm2::model::operations::add_avm2_item::AddAvm2Item;
    use crate::flash::abc::avm2::model::post_increment_avm2_item::PostIncrementAvm2Item;
    use crate::graph::item_arena::alloc_current;
    use crate::graph::model::shared_item::SharedItem;
    use crate::graph::type_item::TypeItem;
    use crate::graph::unit_arena::must_rc;

    /// IncLocalI instruction behavior (Java `IncLocalIIns`).
    pub struct IncLocalIIns;

    impl InsBehavior for IncLocalIIns {
        fn definition(&self) -> InstructionDefinition {
            instruction_set_at(IncLocalI)
                .cloned()
                .unwrap_or_else(|| InstructionDefinition::unknown(IncLocalI))
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let reg_id = ctx.operand(0);
            let mut is_post = false;
            if !ctx.stack.is_empty()
                && let Some(top_reg) = ctx
                    .stack
                    .peek_rc()
                    .as_ref()
                    .and_then(|item| item.as_item::<LocalRegAvm2Item>())
                    .map(|item| item.reg_index)
                && top_reg == reg_id
            {
                let (top, _top_ir) = ctx.pop_entry_required();
                ctx.stack.push_auto(
                    alloc_current(Box::new(PostIncrementAvm2Item::new(
                        Some(ctx.ins_rc()),
                        ctx.line_start_instruction.clone(),
                        top,
                        Some(alloc_current(Box::new(TypeItem::int()))),
                    ))),
                    &ctx.local_data.shared,
                    &ctx.local_data.state,
                    crate::ir::Dialect::As3,
                );
                is_post = true;
            }
            if !is_post {
                ctx.stack
                    .add_to_output(alloc_current(Box::new(IncLocalAvm2Item::new(
                        Some(ctx.ins_rc()),
                        ctx.line_start_instruction.clone(),
                        reg_id,
                        Some(alloc_current(Box::new(TypeItem::int()))),
                    ))));
            }
            if let Some(current) = ctx.local_regs.get(&reg_id).copied() {
                let updated = Box::new(AddAvm2Item::new(
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
                    alloc_current(Box::new(SharedItem::new(must_rc(current)))),
                    alloc_current(Box::new(IntegerValueAvm2Item::new(
                        Some(ctx.ins_rc()),
                        ctx.line_start_instruction.clone(),
                        1,
                    ))),
                ));
                ctx.local_regs.insert(reg_id, alloc_current(updated));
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
    //! Upstream `execute` subtracts 1 for increment —
    //! preserved as written.

    use crate::flash::EcmaValue;
    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::instructions::avm2_instructions::IncLocal;
    use crate::flash::abc::avm2::instructions::instruction_set_at;
    use crate::flash::abc::avm2::model::inc_local_avm2_item::IncLocalAvm2Item;
    use crate::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
    use crate::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
    use crate::flash::abc::avm2::model::operations::add_avm2_item::AddAvm2Item;
    use crate::flash::abc::avm2::model::post_increment_avm2_item::PostIncrementAvm2Item;
    use crate::graph::item_arena::alloc_current;
    use crate::graph::model::shared_item::SharedItem;
    use crate::graph::type_item::TypeItem;
    use crate::graph::unit_arena::must_rc;

    /// IncLocal instruction behavior (Java `IncLocalIns`).
    pub struct IncLocalIns;

    impl InsBehavior for IncLocalIns {
        fn definition(&self) -> InstructionDefinition {
            instruction_set_at(IncLocal)
                .cloned()
                .unwrap_or_else(|| InstructionDefinition::unknown(IncLocal))
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let reg_id = ctx.operand(0);
            let mut is_post = false;
            if !ctx.stack.is_empty()
                && let Some(top_reg) = ctx
                    .stack
                    .peek_rc()
                    .as_ref()
                    .and_then(|item| item.as_item::<LocalRegAvm2Item>())
                    .map(|item| item.reg_index)
                && top_reg == reg_id
            {
                let (top, _top_ir) = ctx.pop_entry_required();
                ctx.stack.push_auto(
                    alloc_current(Box::new(PostIncrementAvm2Item::new(
                        Some(ctx.ins_rc()),
                        ctx.line_start_instruction.clone(),
                        top,
                        Some(alloc_current(Box::new(TypeItem::number()))),
                    ))),
                    &ctx.local_data.shared,
                    &ctx.local_data.state,
                    crate::ir::Dialect::As3,
                );
                is_post = true;
            }
            if !is_post {
                ctx.stack
                    .add_to_output(alloc_current(Box::new(IncLocalAvm2Item::new(
                        Some(ctx.ins_rc()),
                        ctx.line_start_instruction.clone(),
                        reg_id,
                        Some(alloc_current(Box::new(TypeItem::number()))),
                    ))));
            }
            if let Some(current) = ctx.local_regs.get(&reg_id).copied() {
                let updated = Box::new(AddAvm2Item::new(
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
                    alloc_current(Box::new(SharedItem::new(must_rc(current)))),
                    alloc_current(Box::new(IntegerValueAvm2Item::new(
                        Some(ctx.ins_rc()),
                        ctx.line_start_instruction.clone(),
                        1,
                    ))),
                ));
                ctx.local_regs.insert(reg_id, alloc_current(updated));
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

pub mod set_local0_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.localregs.SetLocal0Ins`
    //! (behavior core; translate lands with
    //! `SetLocalTypeIns` — see that module).

    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

    use crate::flash::abc::avm2::instructions::avm2_instructions::SetLocal0;
    use crate::flash::abc::avm2::instructions::instruction_set_at;
    use crate::flash::abc::avm2::instructions::localregs::set_local_type_ins::SetLocalTypeIns;
    use crate::flash::abc::avm2::instructions::localregs::set_local_type_ins::translate::translate_set_local;

    /// SetLocal0Ins instruction behavior (Java `SetLocal0Ins`).
    pub struct SetLocal0Ins;

    impl InsBehavior for SetLocal0Ins {
        fn definition(&self) -> InstructionDefinition {
            instruction_set_at(SetLocal0)
                .cloned()
                .unwrap_or_else(|| InstructionDefinition::unknown(SetLocal0))
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            translate_set_local(ctx, self.register_id(&ctx.ins));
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

    use crate::flash::abc::avm2::instructions::avm2_instructions::SetLocal1;
    use crate::flash::abc::avm2::instructions::instruction_set_at;
    use crate::flash::abc::avm2::instructions::localregs::set_local_type_ins::SetLocalTypeIns;
    use crate::flash::abc::avm2::instructions::localregs::set_local_type_ins::translate::translate_set_local;

    /// SetLocal1Ins instruction behavior (Java `SetLocal1Ins`).
    pub struct SetLocal1Ins;

    impl InsBehavior for SetLocal1Ins {
        fn definition(&self) -> InstructionDefinition {
            instruction_set_at(SetLocal1)
                .cloned()
                .unwrap_or_else(|| InstructionDefinition::unknown(SetLocal1))
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            translate_set_local(ctx, self.register_id(&ctx.ins));
        }
    }

    impl SetLocalTypeIns for SetLocal1Ins {
        fn register_id(&self, _ins: &Avm2Instruction) -> i32 {
            1
        }
    }
}
