// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped InsBehavior bodies (if_le_ins, if_lt_ins, if_ne_ins, if_nge_ins) — .
//! Each inline module is the former per-class file; enum dispatch in `behavior`.

pub mod if_le_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.jumps.IfLeIns.java`.

    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::if_type_ins::IfTypeIns;
    use crate::flash::abc::avm2::instructions::ins_behavior::{
        InsBehavior, InsTranslateCtx, pop_operand,
    };

    use crate::flash::abc::avm2::model::operations::gt_avm2_item::GtAvm2Item;
    use crate::flash::abc::avm2::model::operations::le_avm2_item::LeAvm2Item;

    /// IfLeIns instruction behavior (Java `IfLeIns`).
    pub struct IfLeIns;

    impl InsBehavior for IfLeIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::IfLe,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::IfLe,
                )
            })
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let (v2, _v2_ir) = ctx.pop_entry_required();
            let (v1, _v1_ir) = ctx.pop_entry_required();
            ctx.stack.push_auto(
                crate::graph::item_arena::alloc_current(Box::new(LeAvm2Item::new(
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
                    crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(v1)),
                    crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(v2)),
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
            let right = pop_operand(lda);
            let left = pop_operand(lda);
            let cmp = crate::flash::ecma::ecma_compare(&left, &right);
            if cmp.is_some_and(|c| c != 1) {
                lda.jump = Some(ins.get_param_as_long(constants, 0));
            }
            Ok(true)
        }

        fn stack_pop_count(
            &self,
            _ins: &Avm2Instruction,
            _abc: Option<&ash_abc_core::structured::Abc>,
        ) -> i32 {
            2
        }
    }

    impl IfTypeIns for IfLeIns {
        fn translate_inverted(&self, ctx: &mut InsTranslateCtx) {
            let (v2, _v2_ir) = ctx.pop_entry_required();
            let (v1, _v1_ir) = ctx.pop_entry_required();
            ctx.stack.push_auto(
                crate::graph::item_arena::alloc_current(Box::new(GtAvm2Item::new(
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

pub mod if_lt_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.jumps.IfLtIns.java`.

    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::if_type_ins::IfTypeIns;
    use crate::flash::abc::avm2::instructions::ins_behavior::{
        InsBehavior, InsTranslateCtx, pop_operand,
    };

    use crate::flash::abc::avm2::model::operations::ge_avm2_item::GeAvm2Item;
    use crate::flash::abc::avm2::model::operations::lt_avm2_item::LtAvm2Item;

    /// IfLtIns instruction behavior (Java `IfLtIns`).
    pub struct IfLtIns;

    impl InsBehavior for IfLtIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::IfLt,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::IfLt,
                )
            })
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let (v2, _v2_ir) = ctx.pop_entry_required();
            let (v1, _v1_ir) = ctx.pop_entry_required();
            ctx.stack.push_auto(
                crate::graph::item_arena::alloc_current(Box::new(LtAvm2Item::new(
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
                    crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(v1)),
                    crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(v2)),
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
            let right = pop_operand(lda);
            let left = pop_operand(lda);
            let cmp = crate::flash::ecma::ecma_compare(&left, &right);
            if cmp == Some(-1) {
                lda.jump = Some(ins.get_param_as_long(constants, 0));
            }
            Ok(true)
        }

        fn stack_pop_count(
            &self,
            _ins: &Avm2Instruction,
            _abc: Option<&ash_abc_core::structured::Abc>,
        ) -> i32 {
            2
        }
    }

    impl IfTypeIns for IfLtIns {
        fn translate_inverted(&self, ctx: &mut InsTranslateCtx) {
            let (v2, _v2_ir) = ctx.pop_entry_required();
            let (v1, _v1_ir) = ctx.pop_entry_required();
            ctx.stack.push_auto(
                crate::graph::item_arena::alloc_current(Box::new(GeAvm2Item::new(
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

pub mod if_ne_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.jumps.IfNeIns.java`.

    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::if_type_ins::IfTypeIns;
    use crate::flash::abc::avm2::instructions::ins_behavior::{
        InsBehavior, InsTranslateCtx, pop_operand,
    };

    use crate::flash::abc::avm2::model::operations::eq_avm2_item::EqAvm2Item;
    use crate::flash::abc::avm2::model::operations::neq_avm2_item::NeqAvm2Item;

    /// IfNeIns instruction behavior (Java `IfNeIns`).
    pub struct IfNeIns;

    impl InsBehavior for IfNeIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::IfNe,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::IfNe,
                )
            })
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let (v2, _v2_ir) = ctx.pop_entry_required();
            let (v1, _v1_ir) = ctx.pop_entry_required();
            ctx.stack.push_auto(
                crate::graph::item_arena::alloc_current(Box::new(NeqAvm2Item::new(
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
                    crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(v1)),
                    crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(v2)),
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
            let right = pop_operand(lda);
            let left = pop_operand(lda);
            if !crate::flash::ecma::ecma_equals(&left, &right) {
                lda.jump = Some(ins.get_param_as_long(constants, 0));
            }
            Ok(true)
        }

        fn stack_pop_count(
            &self,
            _ins: &Avm2Instruction,
            _abc: Option<&ash_abc_core::structured::Abc>,
        ) -> i32 {
            2
        }
    }

    impl IfTypeIns for IfNeIns {
        fn translate_inverted(&self, ctx: &mut InsTranslateCtx) {
            let (v2, _v2_ir) = ctx.pop_entry_required();
            let (v1, _v1_ir) = ctx.pop_entry_required();
            ctx.stack.push_auto(
                crate::graph::item_arena::alloc_current(Box::new(EqAvm2Item::new(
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

pub mod if_nge_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.jumps.IfNGeIns.java`.

    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::if_type_ins::IfTypeIns;
    use crate::flash::abc::avm2::instructions::ins_behavior::{
        InsBehavior, InsTranslateCtx, pop_operand,
    };

    use crate::flash::abc::avm2::model::operations::ge_avm2_item::GeAvm2Item;
    use crate::flash::abc::avm2::model::operations::lt_avm2_item::LtAvm2Item;

    /// IfNGeIns instruction behavior (Java `IfNGeIns`).
    pub struct IfNGeIns;

    impl InsBehavior for IfNGeIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::IfNGe,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::IfNGe,
                )
            })
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let (v2, _v2_ir) = ctx.pop_entry_required();
            let (v1, _v1_ir) = ctx.pop_entry_required();
            ctx.stack.push_auto(
                crate::graph::item_arena::alloc_current(Box::new(LtAvm2Item::new(
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
                    crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(v1)),
                    crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(v2)),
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
            let right = pop_operand(lda);
            let left = pop_operand(lda);
            let cmp = crate::flash::ecma::ecma_compare(&left, &right);
            if cmp.is_none() || cmp == Some(-1) {
                lda.jump = Some(ins.get_param_as_long(constants, 0));
            }
            Ok(true)
        }

        fn stack_pop_count(
            &self,
            _ins: &Avm2Instruction,
            _abc: Option<&ash_abc_core::structured::Abc>,
        ) -> i32 {
            2
        }
    }

    impl IfTypeIns for IfNGeIns {
        fn translate_inverted(&self, ctx: &mut InsTranslateCtx) {
            let (v2, _v2_ir) = ctx.pop_entry_required();
            let (v1, _v1_ir) = ctx.pop_entry_required();
            ctx.stack.push_auto(
                crate::graph::item_arena::alloc_current(Box::new(GeAvm2Item::new(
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
