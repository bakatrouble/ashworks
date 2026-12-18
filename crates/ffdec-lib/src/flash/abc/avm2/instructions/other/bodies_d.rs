// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped InsBehavior bodies (get_slot_ins, get_super_ins, has_next2_ins, has_next_ins, in_ins, label_ins, next_name_ins) — FLEX-264 S5.
//! Each inline module is the former `other::<name>` file, bodies verbatim
//! with `super::` paths rewritten absolute. Enum dispatch in `behavior`.

pub mod get_slot_ins {
    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.GetSlotIns.java`.
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::instructions::ins_behavior::executing_helpers::{
        search_slot_name, slot_type_of,
    };

    use crate::flash::abc::avm2::model::get_slot_avm2_item::GetSlotAvm2Item;

    /// GetSlot instruction behavior (Java `GetSlotIns`).
    pub struct GetSlotIns;

    impl InsBehavior for GetSlotIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::GetSlot,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::GetSlot,
                )
            })
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let slot_index = ctx.operand(0);
            let obj_in_reg = ctx.pop_required();
            let mut obj = obj_in_reg.get_through_register();
            let (slot_name, real_obj) = search_slot_name(ctx, slot_index, obj.as_ref());
            if let Some(real_obj) = real_obj {
                obj = real_obj;
            }
            let slot_type = slot_type_of(ctx, slot_index, obj.as_ref());
            ctx.stack.push(Box::new(GetSlotAvm2Item::new(
                Some(ctx.ins_rc()),
                ctx.line_start_instruction.clone(),
                obj,
                obj_in_reg,
                slot_index,
                slot_name,
                Some(slot_type),
            )));
        }

        fn stack_pop_count(
            &self,
            _ins: &Avm2Instruction,
            _abc: Option<&abc::structured::Abc>,
        ) -> i32 {
            1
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

pub mod get_super_ins {
    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.GetSuperIns.java`.
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::instructions::ins_behavior::executing_helpers::multiname_stack_extra;
    use crate::flash::abc::avm2::instructions::ins_behavior::resolve_multiname_translate;
    use crate::flash::abc::avm2::instructions::other::get_property_ins::resolve_property_type;

    use crate::flash::abc::avm2::model::get_super_avm2_item::GetSuperAvm2Item;

    /// GetSuper instruction behavior (Java `GetSuperIns`).
    pub struct GetSuperIns;

    impl InsBehavior for GetSuperIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::GetSuper,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::GetSuper,
                )
            })
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let multiname_index = ctx.operand(0);
            let multiname = resolve_multiname_translate(ctx, true, multiname_index);
            let obj = ctx.pop_required();
            let resolution = resolve_property_type(ctx, obj.as_ref(), &multiname);
            ctx.stack.push(Box::new(GetSuperAvm2Item::new(
                Some(ctx.ins_rc()),
                ctx.line_start_instruction.clone(),
                obj,
                Box::new(multiname),
                Some(resolution.type_item),
                Some(resolution.call_type),
                resolution.is_static,
            )));
        }

        fn stack_pop_count(
            &self,
            ins: &Avm2Instruction,
            abc: Option<&abc::structured::Abc>,
        ) -> i32 {
            let multiname_index = ins.operands.first().copied().unwrap_or(0);
            1 + multiname_stack_extra(abc, multiname_index)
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

pub mod has_next2_ins {
    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.HasNext2Ins.java`.
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::model::has_next_avm2_item::HasNextAvm2Item;
    use crate::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
    use crate::graph::type_item::TypeItem;

    /// HasNext2 instruction behavior (Java `HasNext2Ins`).
    pub struct HasNext2Ins;

    impl InsBehavior for HasNext2Ins {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::HasNext2,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::HasNext2,
                )
            })
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let object_reg = ctx.operand(0);
            let index_reg = ctx.operand(1);
            let computed_index = ctx.local_regs.get(&index_reg).map(|item| item.clone_box());
            let computed_object = ctx.local_regs.get(&object_reg).map(|item| item.clone_box());
            ctx.stack.push(Box::new(HasNextAvm2Item::new(
                Some(ctx.ins_rc()),
                ctx.line_start_instruction.clone(),
                Some(Box::new(LocalRegAvm2Item::new(
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
                    index_reg,
                    computed_index,
                    Some(TypeItem::unbounded_boxed()),
                ))),
                Some(Box::new(LocalRegAvm2Item::new(
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
                    object_reg,
                    computed_object,
                    Some(TypeItem::unbounded_boxed()),
                ))),
            )));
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

pub mod has_next_ins {
    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.HasNextIns.java`.
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::model::has_next_avm2_item::HasNextAvm2Item;

    /// HasNextIns instruction behavior (Java `HasNextIns`).
    pub struct HasNextIns;

    impl InsBehavior for HasNextIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::HasNext,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::HasNext,
                )
            })
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let cur_index = ctx.pop_required();
            let obj = ctx.pop_required();
            ctx.stack.push(Box::new(HasNextAvm2Item::new(
                Some(ctx.ins_rc()),
                ctx.line_start_instruction.clone(),
                Some(cur_index),
                Some(obj),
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

pub mod in_ins {
    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.InIns.java`.
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::model::operations::in_avm2_item::InAvm2Item;

    /// InIns instruction behavior (Java `InIns`).
    pub struct InIns;

    impl InsBehavior for InIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::In,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::In,
                )
            })
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let obj = ctx.pop_required();
            let name = ctx.pop_required();
            ctx.stack.push(Box::new(InAvm2Item::new(
                Some(ctx.ins_rc()),
                ctx.line_start_instruction.clone(),
                name,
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

pub mod label_ins {
    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.LabelIns.java`.
    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::InsBehavior;

    /// LabelIns instruction behavior (Java `LabelIns`).
    pub struct LabelIns;

    impl InsBehavior for LabelIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::Label,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::Label,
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

pub mod next_name_ins {
    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.NextNameIns.java`.
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::model::next_name_avm2_item::NextNameAvm2Item;

    /// NextNameIns instruction behavior (Java `NextNameIns`).
    pub struct NextNameIns;

    impl InsBehavior for NextNameIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::NextName,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::NextName,
                )
            })
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let index = ctx.pop_required();
            let obj = ctx.pop_required();
            ctx.stack.push(Box::new(NextNameAvm2Item::new(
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
