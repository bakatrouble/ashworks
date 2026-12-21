// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped InsBehavior bodies (get_scope_object_ins, get_slot_ins, get_super_ins, has_next2_ins, has_next_ins) — .
//! Each inline module is the former per-class file; enum dispatch in `behavior`.

#![expect(
    clippy::expect_used,
    reason = "unit arena installed by translate entry points"
)]

pub mod get_scope_object_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.GetScopeObjectIns.java`.
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::model::undefined_avm2_item::UndefinedAvm2Item;

    use crate::graph::graph_target_item::GraphTargetItem;

    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    /// GetScopeObject instruction behavior (Java
    /// `GetScopeObjectIns`).
    pub struct GetScopeObjectIns;

    impl InsBehavior for GetScopeObjectIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::GetScopeObject,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::GetScopeObject,
                )
            })
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let index = ctx.operand(0);
            // Java `localScopeStack.get(index)`
            // (GetScopeObjectIns.java) throws
            // IndexOutOfBoundsException for an out-of-range
            // index, aborting the whole body in FFDec. The
            // port degrades to an undefined item instead:
            // malformed/obfuscated bytecode whose recorded
            // scope depth disagrees with the graph walk (the
            //  corpus cluster) then still renders
            // the body, with this operand as `undefined`.
            let item: Box<dyn GraphTargetItem> = ctx
                .local_scope_stack
                .items()
                .get(usize::try_from(index).unwrap_or(usize::MAX))
                .map_or_else(
                    || -> Box<dyn GraphTargetItem> {
                        Box::new(UndefinedAvm2Item::new(
                            Some(ctx.ins_rc()),
                            ctx.line_start_instruction.clone(),
                        ))
                    },
                    |item| item.clone_box(),
                );
            ctx.stack
                .push(crate::graph::item_arena::alloc_current(item));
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
            let (obj_in_reg, _obj_in_reg_ir) = ctx.pop_entry_required();
            let mut obj = crate::graph::item_arena::with_item(obj_in_reg, |item| {
                item.get_through_register(crate::graph::item_arena::alloc_current(
                    crate::graph::item_arena::clone_id(obj_in_reg),
                ))
            })
            .expect("unit arena installed");
            let (slot_name, real_obj) =
                search_slot_name(ctx, slot_index, &**crate::graph::unit_arena::must_rc(obj));
            if let Some(real_obj) = real_obj {
                obj = crate::graph::item_arena::alloc_current(real_obj);
            }
            let slot_type =
                slot_type_of(ctx, slot_index, &**crate::graph::unit_arena::must_rc(obj));
            ctx.stack.push_auto(
                crate::graph::item_arena::alloc_current(Box::new(GetSlotAvm2Item::new(
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
                    crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(
                        obj,
                    )),
                    crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(
                        obj_in_reg,
                    )),
                    slot_index,
                    slot_name,
                    Some(crate::graph::item_arena::alloc_current(slot_type)),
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
            let (obj, _obj_ir) = ctx.pop_entry_required();
            let resolution =
                resolve_property_type(ctx, &**crate::graph::unit_arena::must_rc(obj), &multiname);
            ctx.stack.push_auto(
                crate::graph::item_arena::alloc_current(Box::new(GetSuperAvm2Item::new(
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
                    crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(
                        obj,
                    )),
                    crate::graph::item_arena::alloc_current(Box::new(multiname)),
                    Some(crate::graph::item_arena::alloc_current(
                        resolution.type_item,
                    )),
                    Some(crate::graph::item_arena::alloc_current(
                        resolution.call_type,
                    )),
                    resolution.is_static,
                ))),
                ctx.local_data,
                crate::ir::Dialect::As3,
            );
        }

        fn stack_pop_count(
            &self,
            ins: &Avm2Instruction,
            abc: Option<&ash_abc_core::structured::Abc>,
        ) -> i32 {
            let multiname_index = ins.operands.first().copied().unwrap_or(0);
            1 + multiname_stack_extra(abc, multiname_index)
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
            let computed_index = ctx.local_regs.get(&index_reg).cloned();
            let computed_object = ctx.local_regs.get(&object_reg).cloned();
            ctx.stack.push_auto(
                crate::graph::item_arena::alloc_current(Box::new(HasNextAvm2Item::new(
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
                    Some(crate::graph::item_arena::alloc_current(Box::new(
                        LocalRegAvm2Item::new_rc(
                            Some(ctx.ins_rc()),
                            ctx.line_start_instruction.clone(),
                            index_reg,
                            computed_index,
                            Some(crate::graph::item_arena::alloc_current(
                                TypeItem::unbounded_boxed(),
                            )),
                        ),
                    ))),
                    Some(crate::graph::item_arena::alloc_current(Box::new(
                        LocalRegAvm2Item::new_rc(
                            Some(ctx.ins_rc()),
                            ctx.line_start_instruction.clone(),
                            object_reg,
                            computed_object,
                            Some(crate::graph::item_arena::alloc_current(
                                TypeItem::unbounded_boxed(),
                            )),
                        ),
                    ))),
                ))),
                ctx.local_data,
                crate::ir::Dialect::As3,
            );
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
            let (cur_index, _cur_index_ir) = ctx.pop_entry_required();
            let (obj, _obj_ir) = ctx.pop_entry_required();
            ctx.stack.push_auto(
                crate::graph::item_arena::alloc_current(Box::new(HasNextAvm2Item::new(
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
                    Some(crate::graph::item_arena::alloc_current(
                        crate::graph::item_arena::clone_id(cur_index),
                    )),
                    Some(crate::graph::item_arena::alloc_current(
                        crate::graph::item_arena::clone_id(obj),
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
