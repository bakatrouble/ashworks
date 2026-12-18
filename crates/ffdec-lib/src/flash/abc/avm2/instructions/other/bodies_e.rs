// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped InsBehavior bodies (next_value_ins, nop_ins, return_value_ins, return_void_ins, set_global_slot_ins) — FLEX-264 S5.
//! Each inline module is the former `other::<name>` file, bodies verbatim
//! with `super::` paths rewritten absolute. Enum dispatch in `behavior`.

pub mod next_value_ins {
    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.NextValueIns.java`.
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::model::next_value_avm2_item::NextValueAvm2Item;

    /// NextValueIns instruction behavior (Java `NextValueIns`).
    pub struct NextValueIns;

    impl InsBehavior for NextValueIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::NextValue,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::NextValue,
                )
            })
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let index = ctx.pop_required();
            let obj = ctx.pop_required();
            ctx.stack.push(Box::new(NextValueAvm2Item::new(
                Some(ctx.ins_rc()),
                ctx.line_start_instruction.clone(),
                index,
                obj,
            )));
        }

        fn stack_pop_count(
            &self,
            _ins: &Avm2Instruction,
            _abc: Option<&abc::structured::Abc>,
        ) -> i32 {
            2
        }

        fn stack_push_count(
            &self,
            _ins: &Avm2Instruction,
            _abc: Option<&abc::structured::Abc>,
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

    use crate::flash::abc::avm2::instructions::ins_behavior::InsBehavior;

    /// NopIns instruction behavior (Java `NopIns`).
    pub struct NopIns;

    impl InsBehavior for NopIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::Nop,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::Nop,
                )
            })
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

    use crate::flash::abc::avm2::model::return_value_avm2_item::ReturnValueAvm2Item;
    use crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
    use crate::graph::graph_target_item::GraphTargetItem;

    /// ReturnValue instruction behavior (Java
    /// `ReturnValueIns`).
    pub struct ReturnValueIns;

    impl InsBehavior for ReturnValueIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::ReturnValue,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::ReturnValue,
                )
            })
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
            if let Some(set_local) = value.as_any().downcast_ref::<SetLocalAvm2Item>()
                && let Some(inner) = set_local.base().value.as_ref().map(|item| item.clone_box())
            {
                value = inner;
            }
            ctx.stack.add_to_output(Box::new(ReturnValueAvm2Item::new(
                Some(ctx.ins_rc()),
                ctx.line_start_instruction.clone(),
                Some(value),
            )));
        }

        fn stack_pop_count(
            &self,
            _ins: &Avm2Instruction,
            _abc: Option<&abc::structured::Abc>,
        ) -> i32 {
            1
        }

        fn is_exit_instruction(&self) -> bool {
            true
        }
    }
}

pub mod return_void_ins {
    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.ReturnVoidIns.java`.
    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::EcmaValue;

    use crate::flash::abc::avm2::model::return_value_avm2_item::ReturnValueAvm2Item;
    use crate::flash::abc::avm2::model::return_void_avm2_item::ReturnVoidAvm2Item;
    use crate::flash::abc::avm2::model::undefined_avm2_item::UndefinedAvm2Item;

    /// ReturnVoid instruction behavior (Java `ReturnVoidIns`).
    pub struct ReturnVoidIns;

    impl InsBehavior for ReturnVoidIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::ReturnVoid,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::ReturnVoid,
                )
            })
        }

        fn execute(
            &self,
            lda: &mut LocalDataArea,
            _constants: &Avm2ConstantPool,
            _ins: &Avm2Instruction,
        ) -> Result<bool, Avm2ExecutionException> {
            lda.return_value = Some(EcmaValue::Undefined);
            Ok(true)
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            if returns_value(ctx) {
                // Haxe returns without a value from typed
                // functions (upstream rationale).
                ctx.stack.add_to_output(Box::new(ReturnValueAvm2Item::new(
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
                    Some(Box::new(UndefinedAvm2Item::new(
                        Some(ctx.ins_rc()),
                        ctx.line_start_instruction.clone(),
                    ))),
                )));
                return;
            }
            ctx.stack.add_to_output(Box::new(ReturnVoidAvm2Item::new(
                Some(ctx.ins_rc()),
                ctx.line_start_instruction.clone(),
            )));
        }

        fn is_exit_instruction(&self) -> bool {
            true
        }
    }

    /// Java `returnsValue`: the method declares a return
    /// type other than void and *.
    fn returns_value(ctx: &InsTranslateCtx) -> bool {
        let (Some(body), Some(abc), Some(constants)) = (
            ctx.method_body.as_deref(),
            ctx.local_data.abc.as_deref(),
            ctx.local_data.constants_avm2.as_ref(),
        ) else {
            return false;
        };
        let method_info = body.method;
        let Some(method) = abc
            .methods
            .get(usize::try_from(method_info).ok().unwrap_or(usize::MAX))
        else {
            return false;
        };
        let ret_type = i32::try_from(method.return_type).unwrap_or(i32::MAX);
        if ret_type == 0 {
            return false;
        }
        let name_index = constants.multiname_name_index(ret_type);
        name_index > 0 && constants.get_string(name_index) != "void"
    }
}

pub mod set_global_slot_ins {
    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.SetGlobalSlotIns`.

    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

    use crate::flash::abc::avm2::instructions::other::set_slot_ins::handle_set_slot;

    use crate::flash::abc::avm2::model::global_avm2_item::GlobalAvm2Item;

    /// SetGlobalSlot instruction behavior (Java
    /// `SetGlobalSlotIns`, implements `SetTypeIns`).
    pub struct SetGlobalSlotIns;

    impl InsBehavior for SetGlobalSlotIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::SetGlobalSlot,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::SetGlobalSlot,
                )
            })
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let slot_index = ctx.operand(0);
            ctx.stack.allow_swap(ctx.output);
            let value = ctx.pop_required();
            let obj = Box::new(GlobalAvm2Item::new(
                Some(ctx.ins_rc()),
                ctx.line_start_instruction.clone(),
            )) as Box<dyn crate::graph::graph_target_item::GraphTargetItem>;
            handle_set_slot(ctx, slot_index, obj.as_ref(), value);
        }

        fn stack_pop_count(
            &self,
            _ins: &Avm2Instruction,
            _abc: Option<&abc::structured::Abc>,
        ) -> i32 {
            1
        }
    }
}
