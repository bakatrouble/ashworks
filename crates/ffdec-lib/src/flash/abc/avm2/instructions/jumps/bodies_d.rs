// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped InsBehavior bodies (if_strict_ne_ins, if_true_ins, jump_ins, lookup_switch_ins) — .
//! Each inline module is the former per-class file; enum dispatch in `behavior`.

#![expect(
    clippy::expect_used,
    reason = "unit arena installed by translate entry points"
)]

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
            _abc: Option<&ash_abc_core::structured::Abc>,
        ) -> i32 {
            2
        }
    }

    impl IfTypeIns for IfStrictNeIns {
        fn translate_inverted(&self, ctx: &mut InsTranslateCtx) {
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
            _abc: Option<&ash_abc_core::structured::Abc>,
        ) -> i32 {
            1
        }
    }

    impl IfTypeIns for IfTrueIns {
        fn translate_inverted(&self, ctx: &mut InsTranslateCtx) {
            let (v1, _v1_ir) = ctx.pop_entry_required();
            ctx.stack.push(
                crate::graph::item_arena::with_item(v1, |item| {
                    item.invert(
                        None,
                        crate::graph::item_arena::alloc_current(
                            crate::graph::item_arena::clone_id(v1),
                        ),
                    )
                })
                .expect("unit arena installed"),
            );
        }
    }
}

pub mod jump_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.jumps.JumpIns.java`.

    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::if_type_ins::IfTypeIns;
    use crate::flash::abc::avm2::instructions::ins_behavior::InsBehavior;

    /// Jump instruction behavior (Java `JumpIns`).
    pub struct JumpIns;

    impl InsBehavior for JumpIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::Jump,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::Jump,
                )
            })
        }

        fn execute(
            &self,
            lda: &mut LocalDataArea,
            constants: &Avm2ConstantPool,
            ins: &Avm2Instruction,
        ) -> Result<bool, Avm2ExecutionException> {
            lda.jump = Some(ins.get_param_as_long(constants, 0));
            Ok(true)
        }

        // Java translate/translateInverted bodies are empty
        // upstream (no-ops).
    }

    impl IfTypeIns for JumpIns {}
}

pub mod lookup_switch_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.jumps.LookupSwitchIns.java`.

    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

    use crate::flash::abc::avm2::instructions::ins_behavior::InsBehavior;

    /// LookupSwitch instruction behavior (Java
    /// `LookupSwitchIns`).
    pub struct LookupSwitchIns;

    impl InsBehavior for LookupSwitchIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::LookupSwitch,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::LookupSwitch,
                )
            })
        }

        // Java translate body is commented out upstream
        // (no-op); no execute override (default false).

        fn stack_pop_count(
            &self,
            _ins: &Avm2Instruction,
            _abc: Option<&ash_abc_core::structured::Abc>,
        ) -> i32 {
            1
        }
    }
}
