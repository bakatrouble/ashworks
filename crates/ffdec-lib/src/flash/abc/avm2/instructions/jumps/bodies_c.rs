// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped InsBehavior bodies (if_nle_ins, if_nlt_ins, if_strict_eq_ins, if_strict_ne_ins, if_true_ins) — FLEX-264 S5.
//! Each inline module is the former `jumps::<name>` file, bodies verbatim
//! with `super::` paths rewritten absolute. Enum dispatch in `behavior`.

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
            let v2 = ctx.pop_required();
            let v1 = ctx.pop_required();
            ctx.stack.push(Box::new(GtAvm2Item::new(
                Some(ctx.ins_rc()),
                ctx.line_start_instruction.clone(),
                v1,
                v2,
            )));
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
            _abc: Option<&abc::structured::Abc>,
        ) -> i32 {
            2
        }
    }

    impl IfTypeIns for IfNLeIns {
        fn translate_inverted(&self, ctx: &mut InsTranslateCtx) {
            let v2 = ctx.pop_required();
            let v1 = ctx.pop_required();
            ctx.stack.push(Box::new(LeAvm2Item::new(
                Some(ctx.ins_rc()),
                ctx.line_start_instruction.clone(),
                v1,
                v2,
            )));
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
            let v2 = ctx.pop_required();
            let v1 = ctx.pop_required();
            ctx.stack.push(Box::new(GeAvm2Item::new(
                Some(ctx.ins_rc()),
                ctx.line_start_instruction.clone(),
                v1,
                v2,
            )));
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
            _abc: Option<&abc::structured::Abc>,
        ) -> i32 {
            2
        }
    }

    impl IfTypeIns for IfNLtIns {
        fn translate_inverted(&self, ctx: &mut InsTranslateCtx) {
            let v2 = ctx.pop_required();
            let v1 = ctx.pop_required();
            ctx.stack.push(Box::new(LtAvm2Item::new(
                Some(ctx.ins_rc()),
                ctx.line_start_instruction.clone(),
                v1,
                v2,
            )));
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
            let v2 = ctx.pop_required();
            let v1 = ctx.pop_required();
            ctx.stack.push(Box::new(StrictEqAvm2Item::new(
                Some(ctx.ins_rc()),
                ctx.line_start_instruction.clone(),
                v1,
                v2,
            )));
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
            _abc: Option<&abc::structured::Abc>,
        ) -> i32 {
            2
        }
    }

    impl IfTypeIns for IfStrictEqIns {
        fn translate_inverted(&self, ctx: &mut InsTranslateCtx) {
            let v2 = ctx.pop_required();
            let v1 = ctx.pop_required();
            ctx.stack.push(Box::new(StrictNeqAvm2Item::new(
                Some(ctx.ins_rc()),
                ctx.line_start_instruction.clone(),
                v1,
                v2,
            )));
        }
    }
}

pub mod if_strict_ne_ins {
    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.jumps.IfStrictNeIns.java`.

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

    /// IfStrictNeIns instruction behavior (Java `IfStrictNeIns`).
    pub struct IfStrictNeIns;

    impl InsBehavior for IfStrictNeIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::IfStrictNe,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::IfStrictNe,
                )
            })
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let v2 = ctx.pop_required();
            let v1 = ctx.pop_required();
            ctx.stack.push(Box::new(StrictNeqAvm2Item::new(
                Some(ctx.ins_rc()),
                ctx.line_start_instruction.clone(),
                v1,
                v2,
            )));
        }

        fn execute(
            &self,
            lda: &mut LocalDataArea,
            constants: &Avm2ConstantPool,
            ins: &Avm2Instruction,
        ) -> Result<bool, Avm2ExecutionException> {
            let right = pop_operand(lda);
            let left = pop_operand(lda);
            if !crate::flash::ecma::ecma_strict_equals(&left, &right) {
                lda.jump = Some(ins.get_param_as_long(constants, 0));
            }
            Ok(true)
        }

        fn stack_pop_count(
            &self,
            _ins: &Avm2Instruction,
            _abc: Option<&abc::structured::Abc>,
        ) -> i32 {
            2
        }
    }

    impl IfTypeIns for IfStrictNeIns {
        fn translate_inverted(&self, ctx: &mut InsTranslateCtx) {
            let v2 = ctx.pop_required();
            let v1 = ctx.pop_required();
            ctx.stack.push(Box::new(StrictEqAvm2Item::new(
                Some(ctx.ins_rc()),
                ctx.line_start_instruction.clone(),
                v1,
                v2,
            )));
        }
    }
}

pub mod if_true_ins {
    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.jumps.IfTrueIns.java`.

    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::if_type_ins::IfTypeIns;
    use crate::flash::abc::avm2::instructions::ins_behavior::{
        InsBehavior, InsTranslateCtx, pop_operand,
    };

    /// IfTrue instruction behavior (Java `IfTrueIns`).
    pub struct IfTrueIns;

    impl InsBehavior for IfTrueIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::IfTrue,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::IfTrue,
                )
            })
        }

        // Java translate body is commented out upstream (no-op).

        fn execute(
            &self,
            lda: &mut LocalDataArea,
            constants: &Avm2ConstantPool,
            ins: &Avm2Instruction,
        ) -> Result<bool, Avm2ExecutionException> {
            let value = pop_operand(lda);
            if value.to_boolean() {
                lda.jump = Some(ins.get_param_as_long(constants, 0));
            }
            Ok(true)
        }

        fn stack_pop_count(
            &self,
            _ins: &Avm2Instruction,
            _abc: Option<&abc::structured::Abc>,
        ) -> i32 {
            1
        }
    }

    impl IfTypeIns for IfTrueIns {
        fn translate_inverted(&self, ctx: &mut InsTranslateCtx) {
            let v1 = ctx.pop_required();
            ctx.stack.push(v1.invert(None));
        }
    }
}
