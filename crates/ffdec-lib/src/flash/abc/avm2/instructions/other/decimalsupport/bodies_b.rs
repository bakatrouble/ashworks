// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped InsBehavior bodies (decrement_p_ins, divide_p_ins, inc_local_p_ins, increment_p_ins, modulo_p_ins) — .
//! Each inline module is the former per-class file; enum dispatch in `behavior`.

pub mod decrement_p_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.decimalsupport.DecrementPIns.java`.
    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_verify_error_exception::Avm2VerifyErrorException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::executing_helpers::verify_no_flash_player;
    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::model::decrement_avm2_item::DecrementAvm2Item;

    /// DecrementPIns instruction behavior (Java `DecrementPIns`).
    pub struct DecrementPIns;

    impl InsBehavior for DecrementPIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::DecrementP,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::DecrementP,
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
            let (value, _value_ir) = ctx.pop_entry_required();
            ctx.stack.push_auto(
                crate::graph::item_arena::alloc_current(Box::new(DecrementAvm2Item::new(
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
                    Some(crate::graph::item_arena::alloc_current(
                        crate::graph::item_arena::clone_id(value),
                    )),
                ))),
                ctx.local_data,
                crate::ir::Dialect::As3,
            );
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
    }
}

pub mod divide_p_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.decimalsupport.DividePIns.java`.
    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_verify_error_exception::Avm2VerifyErrorException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::executing_helpers::verify_no_flash_player;
    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::model::operations::divide_avm2_item::DivideAvm2Item;

    /// DividePIns instruction behavior (Java `DividePIns`).
    pub struct DividePIns;

    impl InsBehavior for DividePIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::DivideP,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::DivideP,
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
                crate::graph::item_arena::alloc_current(Box::new(DivideAvm2Item::new(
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

pub mod inc_local_p_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.decimalsupport.IncLocalPIns.java`.
    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_verify_error_exception::Avm2VerifyErrorException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::executing_helpers::verify_no_flash_player;
    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::model::inc_local_avm2_item::IncLocalAvm2Item;
    use crate::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
    use crate::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
    use crate::flash::abc::avm2::model::operations::add_avm2_item::AddAvm2Item;
    use crate::flash::abc::avm2::model::post_increment_avm2_item::PostIncrementAvm2Item;
    use crate::graph::graph_target_item::GraphTargetItem;
    use crate::graph::type_item::TypeItem;

    /// IncLocalPIns instruction behavior (Java `IncLocalPIns`).
    pub struct IncLocalPIns;

    impl InsBehavior for IncLocalPIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::IncLocalP,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::IncLocalP,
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
                    crate::graph::item_arena::alloc_current(Box::new(PostIncrementAvm2Item::new(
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
                ctx.stack.add_to_output(Box::new(IncLocalAvm2Item::new(
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
                    reg_id,
                    Some(crate::graph::item_arena::alloc_current(decimal_type())),
                )));
            }
            if let Some(current) = ctx.local_regs.get(&reg_id).copied() {
                let updated = Box::new(AddAvm2Item::new(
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

pub mod increment_p_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.decimalsupport.IncrementPIns.java`.
    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_verify_error_exception::Avm2VerifyErrorException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::executing_helpers::verify_no_flash_player;
    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::model::increment_avm2_item::IncrementAvm2Item;

    /// IncrementPIns instruction behavior (Java `IncrementPIns`).
    pub struct IncrementPIns;

    impl InsBehavior for IncrementPIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::IncrementP,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::IncrementP,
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
            let (value, _value_ir) = ctx.pop_entry_required();
            ctx.stack.push_auto(
                crate::graph::item_arena::alloc_current(Box::new(IncrementAvm2Item::new(
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
                    Some(crate::graph::item_arena::alloc_current(
                        crate::graph::item_arena::clone_id(value),
                    )),
                ))),
                ctx.local_data,
                crate::ir::Dialect::As3,
            );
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
    }
}

pub mod modulo_p_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.decimalsupport.ModuloPIns.java`.
    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_verify_error_exception::Avm2VerifyErrorException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::executing_helpers::verify_no_flash_player;
    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::model::operations::modulo_avm2_item::ModuloAvm2Item;

    /// ModuloPIns instruction behavior (Java `ModuloPIns`).
    pub struct ModuloPIns;

    impl InsBehavior for ModuloPIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::ModuloP,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::ModuloP,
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
                crate::graph::item_arena::alloc_current(Box::new(ModuloAvm2Item::new(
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
