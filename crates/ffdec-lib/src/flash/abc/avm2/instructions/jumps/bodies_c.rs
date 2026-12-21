// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped InsBehavior bodies (if_ngt_ins, if_nle_ins, if_nlt_ins, if_strict_eq_ins) — .
//! Each inline module is the former per-class file; enum dispatch in `behavior`.

pub mod if_ngt_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.jumps.IfNGtIns.java`.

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

    /// IfNGtIns instruction behavior (Java `IfNGtIns`).
    pub struct IfNGtIns;

    impl InsBehavior for IfNGtIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::IfNGt,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::IfNGt,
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
            if cmp.is_none() || cmp != Some(1) {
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

    impl IfTypeIns for IfNGtIns {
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

pub mod if_nle_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.jumps.IfNLeIns.java`.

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

    /// IfNLeIns instruction behavior (Java `IfNLeIns`).
    pub struct IfNLeIns;

    impl InsBehavior for IfNLeIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::IfNLe,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::IfNLe,
                )
            })
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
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

        fn execute(
            &self,
            lda: &mut LocalDataArea,
            constants: &Avm2ConstantPool,
            ins: &Avm2Instruction,
        ) -> Result<bool, Avm2ExecutionException> {
            let right = pop_operand(lda);
            let left = pop_operand(lda);
            let cmp = crate::flash::ecma::ecma_compare(&left, &right);
            if cmp.is_none() || cmp == Some(1) {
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

    impl IfTypeIns for IfNLeIns {
        fn translate_inverted(&self, ctx: &mut InsTranslateCtx) {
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
    }
}

pub mod if_nlt_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.jumps.IfNLtIns.java`.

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

    /// IfNLtIns instruction behavior (Java `IfNLtIns`).
    pub struct IfNLtIns;

    impl InsBehavior for IfNLtIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::IfNLt,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::IfNLt,
                )
            })
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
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

        fn execute(
            &self,
            lda: &mut LocalDataArea,
            constants: &Avm2ConstantPool,
            ins: &Avm2Instruction,
        ) -> Result<bool, Avm2ExecutionException> {
            let right = pop_operand(lda);
            let left = pop_operand(lda);
            let cmp = crate::flash::ecma::ecma_compare(&left, &right);
            if cmp.is_none() || cmp != Some(-1) {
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

    impl IfTypeIns for IfNLtIns {
        fn translate_inverted(&self, ctx: &mut InsTranslateCtx) {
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
    }
}

pub mod if_strict_eq_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.jumps.IfStrictEqIns.java`.

    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::if_type_ins::IfTypeIns;
    use crate::flash::abc::avm2::instructions::ins_behavior::{
        InsBehavior, InsTranslateCtx, pop_operand,
    };

    use crate::flash::abc::avm2::model::operations::strict_eq_avm2_item::StrictEqAvm2Item;
    use crate::flash::abc::avm2::model::operations::strict_neq_avm2_item::StrictNeqAvm2Item;

    /// IfStrictEqIns instruction behavior (Java `IfStrictEqIns`).
    pub struct IfStrictEqIns;

    impl InsBehavior for IfStrictEqIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::IfStrictEq,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::IfStrictEq,
                )
            })
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let (v2, _v2_ir) = ctx.pop_entry_required();
            let (v1, _v1_ir) = ctx.pop_entry_required();
            ctx.stack.push_auto(
                crate::graph::item_arena::alloc_current(Box::new(StrictEqAvm2Item::new(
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
            if crate::flash::ecma::ecma_strict_equals(&left, &right) {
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

    impl IfTypeIns for IfStrictEqIns {
        fn translate_inverted(&self, ctx: &mut InsTranslateCtx) {
            let (v2, _v2_ir) = ctx.pop_entry_required();
            let (v1, _v1_ir) = ctx.pop_entry_required();
            ctx.stack.push_auto(
                crate::graph::item_arena::alloc_current(Box::new(StrictNeqAvm2Item::new(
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
