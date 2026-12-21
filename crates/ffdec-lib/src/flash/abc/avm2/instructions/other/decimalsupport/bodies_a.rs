// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped InsBehavior bodies (add_p_ins, convert_m_ins, convert_mp_ins, dec_local_p_ins) — .
//! Each inline module is the former per-class file; enum dispatch in `behavior`.

pub mod add_p_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.decimalsupport.AddPIns.java`.
    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_verify_error_exception::Avm2VerifyErrorException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::executing_helpers::verify_no_flash_player;
    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::model::operations::add_avm2_item::AddAvm2Item;

    /// AddPIns instruction behavior (Java `AddPIns`).
    pub struct AddPIns;

    impl InsBehavior for AddPIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::AddP,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::AddP,
                )
            })
        }

        fn verify(
            &self,
            lda: &LocalDataArea,
            constants: &Avm2ConstantPool,
            ins: &Avm2Instruction,
        ) -> Result<(), Avm2VerifyErrorException> {
            verify_no_flash_player(&self.definition(), lda, constants, ins)
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let (v2, _v2_ir) = ctx.pop_entry_required();
            let (v1, _v1_ir) = ctx.pop_entry_required();
            ctx.stack.push_auto(
                crate::graph::item_arena::alloc_current(Box::new(AddAvm2Item::new(
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
                    crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(v1)),
                    crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(v2)),
                ))),
                ctx.local_data,
                crate::ir::Dialect::As3,
            );
        }
    }
}

pub mod convert_m_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.decimalsupport.ConvertMIns.java`.
    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_verify_error_exception::Avm2VerifyErrorException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::executing_helpers::verify_no_flash_player;
    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::instructions::types::coerce_or_convert_type_ins::CoerceOrConvertTypeIns;

    use crate::flash::abc::avm2::model::convert_avm2_item::ConvertAvm2Item;
    use crate::graph::graph_target_item::GraphTargetItem;
    use crate::graph::type_item::TypeItem;

    /// ConvertMIns instruction behavior (Java `ConvertMIns`).
    /// Not dispatched: `ConvertFIns`/`UnPlusIns` win opcode
    /// 0x79/0x7A in the instruction-set preference rules
    /// (mirrors the upstream table).
    pub struct ConvertMIns;

    impl InsBehavior for ConvertMIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::ConvertM,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::ConvertM,
                )
            })
        }

        fn verify(
            &self,
            lda: &LocalDataArea,
            constants: &Avm2ConstantPool,
            ins: &Avm2Instruction,
        ) -> Result<(), Avm2VerifyErrorException> {
            verify_no_flash_player(&self.definition(), lda, constants, ins)
        }

        fn stack_pop_count(
            &self,
            _ins: &Avm2Instruction,
            _abc: Option<&ash_abc_core::structured::Abc>,
        ) -> i32 {
            1
        }

        fn stack_push_count(
            &self,
            _ins: &Avm2Instruction,
            _abc: Option<&ash_abc_core::structured::Abc>,
        ) -> i32 {
            1
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let (value, _value_ir) = ctx.pop_entry_required();
            ctx.stack.push_auto(
                crate::graph::item_arena::alloc_current(Box::new(ConvertAvm2Item::new(
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
                    crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(
                        value,
                    )),
                    crate::graph::item_arena::alloc_current(Box::new(TypeItem::from_name(Some(
                        "decimal",
                    )))),
                ))),
                ctx.local_data,
                crate::ir::Dialect::As3,
            );
        }

        fn target_type(&self, _ctx: &InsTranslateCtx) -> Option<Box<dyn GraphTargetItem>> {
            Some(Box::new(TypeItem::from_name(Some("decimal"))))
        }
    }

    impl CoerceOrConvertTypeIns for ConvertMIns {}
}

pub mod convert_mp_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.decimalsupport.ConvertMPIns.java`.
    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_verify_error_exception::Avm2VerifyErrorException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::executing_helpers::verify_no_flash_player;
    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::instructions::types::coerce_or_convert_type_ins::CoerceOrConvertTypeIns;

    use crate::flash::abc::avm2::model::convert_avm2_item::ConvertAvm2Item;
    use crate::graph::graph_target_item::GraphTargetItem;
    use crate::graph::type_item::TypeItem;

    /// ConvertMPIns instruction behavior (Java `ConvertMPIns`).
    /// Not dispatched: `ConvertFIns`/`UnPlusIns` win opcode
    /// 0x79/0x7A in the instruction-set preference rules
    /// (mirrors the upstream table).
    pub struct ConvertMPIns;

    impl InsBehavior for ConvertMPIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::ConvertMP,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::ConvertMP,
                )
            })
        }

        fn verify(
            &self,
            lda: &LocalDataArea,
            constants: &Avm2ConstantPool,
            ins: &Avm2Instruction,
        ) -> Result<(), Avm2VerifyErrorException> {
            verify_no_flash_player(&self.definition(), lda, constants, ins)
        }

        fn stack_pop_count(
            &self,
            _ins: &Avm2Instruction,
            _abc: Option<&ash_abc_core::structured::Abc>,
        ) -> i32 {
            1
        }

        fn stack_push_count(
            &self,
            _ins: &Avm2Instruction,
            _abc: Option<&ash_abc_core::structured::Abc>,
        ) -> i32 {
            1
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let (value, _value_ir) = ctx.pop_entry_required();
            ctx.stack.push_auto(
                crate::graph::item_arena::alloc_current(Box::new(ConvertAvm2Item::new(
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
                    crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(
                        value,
                    )),
                    crate::graph::item_arena::alloc_current(Box::new(TypeItem::from_name(Some(
                        "decimal",
                    )))),
                ))),
                ctx.local_data,
                crate::ir::Dialect::As3,
            );
        }

        fn target_type(&self, _ctx: &InsTranslateCtx) -> Option<Box<dyn GraphTargetItem>> {
            Some(Box::new(TypeItem::from_name(Some("decimal"))))
        }
    }

    impl CoerceOrConvertTypeIns for ConvertMPIns {}
}

pub mod dec_local_p_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.decimalsupport.DecLocalPIns.java`.
    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_verify_error_exception::Avm2VerifyErrorException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::executing_helpers::verify_no_flash_player;
    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::model::dec_local_avm2_item::DecLocalAvm2Item;
    use crate::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
    use crate::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
    use crate::flash::abc::avm2::model::operations::subtract_avm2_item::SubtractAvm2Item;
    use crate::flash::abc::avm2::model::post_decrement_avm2_item::PostDecrementAvm2Item;
    use crate::graph::graph_target_item::GraphTargetItem;
    use crate::graph::type_item::TypeItem;

    /// DecLocalPIns instruction behavior (Java `DecLocalPIns`).
    pub struct DecLocalPIns;

    impl InsBehavior for DecLocalPIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::DecLocalP,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::DecLocalP,
                )
            })
        }

        fn verify(
            &self,
            lda: &LocalDataArea,
            constants: &Avm2ConstantPool,
            ins: &Avm2Instruction,
        ) -> Result<(), Avm2VerifyErrorException> {
            verify_no_flash_player(&self.definition(), lda, constants, ins)
        }

        fn stack_pop_count(
            &self,
            _ins: &Avm2Instruction,
            _abc: Option<&ash_abc_core::structured::Abc>,
        ) -> i32 {
            0
        }

        fn stack_push_count(
            &self,
            _ins: &Avm2Instruction,
            _abc: Option<&ash_abc_core::structured::Abc>,
        ) -> i32 {
            0
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            // Same shape as IncLocalIns (upstream comment),
            // with the decimal type and the register operand
            // at index 1 (index 0 is the number context).
            let reg_id = ctx.operand(1);
            let decimal_type =
                || Box::new(TypeItem::from_name(Some("decimal"))) as Box<dyn GraphTargetItem>;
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
                        crate::graph::item_arena::alloc_current(
                            crate::graph::item_arena::clone_id(top),
                        ),
                        Some(crate::graph::item_arena::alloc_current(decimal_type())),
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
                    Some(crate::graph::item_arena::alloc_current(decimal_type())),
                )));
            }
            if let Some(current) = ctx.local_regs.get(&reg_id).copied() {
                let updated = Box::new(SubtractAvm2Item::new(
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
                    crate::graph::item_arena::alloc_current(Box::new(
                        crate::graph::model::shared_item::SharedItem::new(
                            crate::graph::unit_arena::must_rc(current),
                        ),
                    )),
                    crate::graph::item_arena::alloc_current(Box::new(IntegerValueAvm2Item::new(
                        Some(ctx.ins_rc()),
                        ctx.line_start_instruction.clone(),
                        1,
                    ))),
                )) as Box<dyn GraphTargetItem>;
                ctx.local_regs
                    .insert(reg_id, crate::graph::item_arena::alloc_current(updated));
            }
            *ctx.local_reg_assignment_ips.entry(reg_id).or_insert(0) += 1;
        }
    }
}
