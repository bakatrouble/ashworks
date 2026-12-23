// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped InsBehavior bodies (in_ins, label_ins, next_name_ins, next_value_ins, nop_ins, return_value_ins) — .
//! Each inline module is the former per-class file; enum dispatch in `behavior`.

pub mod in_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.InIns.java`.
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::instructions::avm2_instructions::In;
    use crate::flash::abc::avm2::instructions::instruction_set_at;
    use crate::flash::abc::avm2::model::operations::in_avm2_item::InAvm2Item;
    use crate::graph::item_arena::alloc_current;

    /// InIns instruction behavior (Java `InIns`).
    pub struct InIns;

    impl InsBehavior for InIns {
        fn definition(&self) -> InstructionDefinition {
            instruction_set_at(In)
                .cloned()
                .unwrap_or_else(|| InstructionDefinition::unknown(In))
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let (obj, _obj_ir) = ctx.pop_entry_required();
            let (name, _name_ir) = ctx.pop_entry_required();
            ctx.stack.push_auto(
                alloc_current(Box::new(InAvm2Item::new(
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
                    name,
                    obj,
                ))),
                &ctx.local_data.shared,
                &ctx.local_data.state,
                crate::ir::Dialect::As3,
            );
        }

        fn stack_pop_count(
            &self,
            _ins: &Avm2Instruction,
            _abc: Option<&ash_abc_core::structured::Abc>,
        ) -> i32 {
            2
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

pub mod label_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.LabelIns.java`.
    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::avm2_instructions::Label;
    use crate::flash::abc::avm2::instructions::ins_behavior::InsBehavior;
    use crate::flash::abc::avm2::instructions::instruction_set_at;

    /// LabelIns instruction behavior (Java `LabelIns`).
    pub struct LabelIns;

    impl InsBehavior for LabelIns {
        fn definition(&self) -> InstructionDefinition {
            instruction_set_at(Label)
                .cloned()
                .unwrap_or_else(|| InstructionDefinition::unknown(Label))
        }

        fn execute(
            &self,
            _lda: &mut LocalDataArea,
            _constants: &Avm2ConstantPool,
            _ins: &Avm2Instruction,
        ) -> Result<bool, Avm2ExecutionException> {
            // Java: do nothing / no-op, return true.
            Ok(true)
        }
    }
}

pub mod next_name_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.NextNameIns.java`.
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::instructions::avm2_instructions::NextName;
    use crate::flash::abc::avm2::instructions::instruction_set_at;
    use crate::flash::abc::avm2::model::next_name_avm2_item::NextNameAvm2Item;
    use crate::graph::item_arena::alloc_current;

    /// NextNameIns instruction behavior (Java `NextNameIns`).
    pub struct NextNameIns;

    impl InsBehavior for NextNameIns {
        fn definition(&self) -> InstructionDefinition {
            instruction_set_at(NextName)
                .cloned()
                .unwrap_or_else(|| InstructionDefinition::unknown(NextName))
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let (index, _index_ir) = ctx.pop_entry_required();
            let (obj, _obj_ir) = ctx.pop_entry_required();
            ctx.stack.push_auto(
                alloc_current(Box::new(NextNameAvm2Item::new(
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
                    index,
                    obj,
                ))),
                &ctx.local_data.shared,
                &ctx.local_data.state,
                crate::ir::Dialect::As3,
            );
        }

        fn stack_pop_count(
            &self,
            _ins: &Avm2Instruction,
            _abc: Option<&ash_abc_core::structured::Abc>,
        ) -> i32 {
            2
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

pub mod next_value_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.NextValueIns.java`.
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::instructions::avm2_instructions::NextValue;
    use crate::flash::abc::avm2::instructions::instruction_set_at;
    use crate::flash::abc::avm2::model::next_value_avm2_item::NextValueAvm2Item;
    use crate::graph::item_arena::alloc_current;

    /// NextValueIns instruction behavior (Java `NextValueIns`).
    pub struct NextValueIns;

    impl InsBehavior for NextValueIns {
        fn definition(&self) -> InstructionDefinition {
            instruction_set_at(NextValue)
                .cloned()
                .unwrap_or_else(|| InstructionDefinition::unknown(NextValue))
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let (index, _index_ir) = ctx.pop_entry_required();
            let (obj, _obj_ir) = ctx.pop_entry_required();
            ctx.stack.push_auto(
                alloc_current(Box::new(NextValueAvm2Item::new(
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
                    index,
                    obj,
                ))),
                &ctx.local_data.shared,
                &ctx.local_data.state,
                crate::ir::Dialect::As3,
            );
        }

        fn stack_pop_count(
            &self,
            _ins: &Avm2Instruction,
            _abc: Option<&ash_abc_core::structured::Abc>,
        ) -> i32 {
            2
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

pub mod nop_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.NopIns.java`.
    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::avm2_instructions::Nop;
    use crate::flash::abc::avm2::instructions::ins_behavior::InsBehavior;
    use crate::flash::abc::avm2::instructions::instruction_set_at;

    /// NopIns instruction behavior (Java `NopIns`).
    pub struct NopIns;

    impl InsBehavior for NopIns {
        fn definition(&self) -> InstructionDefinition {
            instruction_set_at(Nop)
                .cloned()
                .unwrap_or_else(|| InstructionDefinition::unknown(Nop))
        }

        fn execute(
            &self,
            _lda: &mut LocalDataArea,
            _constants: &Avm2ConstantPool,
            _ins: &Avm2Instruction,
        ) -> Result<bool, Avm2ExecutionException> {
            // Java: do nothing / no-op, return true.
            Ok(true)
        }
    }
}

pub mod return_value_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.ReturnValueIns.java`.
    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::instructions::ins_behavior::pop_operand;

    use crate::flash::abc::avm2::instructions::avm2_instructions::ReturnValue;
    use crate::flash::abc::avm2::instructions::instruction_set_at;
    use crate::flash::abc::avm2::model::return_value_avm2_item::ReturnValueAvm2Item;
    use crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
    use crate::graph::graph_target_item::GraphTargetItem;

    use crate::graph::item_arena::alloc_current;
    use crate::graph::item_arena::clone_id;
    use crate::graph::unit_arena::must_rc;

    /// ReturnValue instruction behavior (Java
    /// `ReturnValueIns`).
    pub struct ReturnValueIns;

    impl InsBehavior for ReturnValueIns {
        fn definition(&self) -> InstructionDefinition {
            instruction_set_at(ReturnValue)
                .cloned()
                .unwrap_or_else(|| InstructionDefinition::unknown(ReturnValue))
        }

        fn execute(
            &self,
            lda: &mut LocalDataArea,
            _constants: &Avm2ConstantPool,
            _ins: &Avm2Instruction,
        ) -> Result<bool, Avm2ExecutionException> {
            lda.return_value = Some(pop_operand(lda));
            Ok(true)
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let mut value = ctx.pop_required();
            // Some local register left out (try..finally).
            if let Some(set_local) = must_rc(value).as_item::<SetLocalAvm2Item>()
                && let Some(inner) = set_local.base().value.map(clone_id)
            {
                value = alloc_current(inner);
            }
            ctx.stack
                .add_to_output(alloc_current(Box::new(ReturnValueAvm2Item::new(
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
                    Some(value),
                ))));
        }

        fn stack_pop_count(
            &self,
            _ins: &Avm2Instruction,
            _abc: Option<&ash_abc_core::structured::Abc>,
        ) -> i32 {
            1
        }

        fn is_exit_instruction(&self) -> bool {
            true
        }
    }
}
