// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped InsBehavior bodies (get_descendants_ins, get_global_scope_ins, get_global_slot_ins, get_lex_ins, get_outer_scope_ins) — .
//! Each inline module is the former per-class file; enum dispatch in `behavior`.

pub mod get_descendants_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.GetDescendantsIns.java`.
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::instructions::ins_behavior::executing_helpers::multiname_stack_extra;
    use crate::flash::abc::avm2::instructions::ins_behavior::resolve_multiname_translate;

    use crate::flash::abc::avm2::model::get_descendants_avm2_item::GetDescendantsAvm2Item;

    /// GetDescendants instruction behavior (Java
    /// `GetDescendantsIns`).
    pub struct GetDescendantsIns;

    impl InsBehavior for GetDescendantsIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::GetDescendants,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::GetDescendants,
                )
            })
        }

        // Java execute body is commented out and returns
        // false upstream (trait default ports it).

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let multiname_index = ctx.operand(0);
            let multiname = resolve_multiname_translate(ctx, true, multiname_index);
            let (obj, _obj_ir) = ctx.pop_entry_required();
            ctx.stack.push_auto(
                crate::graph::item_arena::alloc_current(Box::new(GetDescendantsAvm2Item::new(
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
                    crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(
                        obj,
                    )),
                    Some(crate::graph::item_arena::alloc_current(Box::new(multiname))),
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

pub mod get_global_scope_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.GetGlobalScopeIns.java`.
    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::model::global_avm2_item::GlobalAvm2Item;

    /// GetGlobalScope instruction behavior (Java
    /// `GetGlobalScopeIns`).
    pub struct GetGlobalScopeIns;

    impl InsBehavior for GetGlobalScopeIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::GetGlobalScope,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::GetGlobalScope,
                )
            })
        }

        fn execute(
            &self,
            _lda: &mut LocalDataArea,
            _constants: &Avm2ConstantPool,
            _ins: &Avm2Instruction,
        ) -> Result<bool, Avm2ExecutionException> {
            Ok(false)
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            ctx.stack.push_auto(
                crate::graph::item_arena::alloc_current(Box::new(GlobalAvm2Item::new(
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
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

pub mod get_global_slot_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.GetGlobalSlotIns.java`.
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::instructions::ins_behavior::executing_helpers::{
        search_slot_name, slot_type_of,
    };

    use crate::flash::abc::avm2::model::get_slot_avm2_item::GetSlotAvm2Item;
    use crate::flash::abc::avm2::model::global_avm2_item::GlobalAvm2Item;

    /// GetGlobalSlot instruction behavior (Java
    /// `GetGlobalSlotIns`).
    pub struct GetGlobalSlotIns;

    impl InsBehavior for GetGlobalSlotIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::GetGlobalSlot,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::GetGlobalSlot,
                )
            })
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let slot_index = ctx.operand(0);
            let obj = GlobalAvm2Item::new(Some(ctx.ins_rc()), ctx.line_start_instruction.clone());
            let (slot_name, _real_obj) = search_slot_name(ctx, slot_index, &obj);
            let slot_type = slot_type_of(ctx, slot_index, &obj);
            ctx.stack.push_auto(
                crate::graph::item_arena::alloc_current(Box::new(GetSlotAvm2Item::new(
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
                    crate::graph::item_arena::alloc_current(Box::new(obj.clone())),
                    crate::graph::item_arena::alloc_current(Box::new(obj)),
                    slot_index,
                    slot_name,
                    Some(crate::graph::item_arena::alloc_current(slot_type)),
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

pub mod get_lex_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.GetLexIns.java`.
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::instructions::ins_behavior::executing_helpers::{
        multiname_str, scan_slot_const_type,
    };
    use crate::flash::abc::avm2::instructions::other::get_property_ins::PropertyTypeResolution;

    use crate::flash::abc::avm2::model::get_lex_avm2_item::GetLexAvm2Item;
    use crate::graph::type_item::TypeItem;

    /// Java `GetLexIns.resolveLexType` (AbcIndexing
    /// branches skipped while there is no `abcIndex`;
    /// Java guards them with `abcIndex != null`).
    #[must_use]
    pub fn resolve_lex_type(ctx: &InsTranslateCtx, multiname_index: i32) -> PropertyTypeResolution {
        let mut resolution = PropertyTypeResolution {
            type_item: Box::new(TypeItem::unknown()),
            call_type: Box::new(TypeItem::unknown()),
            is_static: false,
        };
        let multiname_string = multiname_str(ctx, multiname_index);
        if let Some(ty) = scan_slot_const_type(ctx, &multiname_string) {
            resolution.type_item = ty.clone_box();
            resolution.call_type = ty;
        }
        resolution
    }

    /// GetLex instruction behavior (Java `GetLexIns`).
    pub struct GetLexIns;

    impl InsBehavior for GetLexIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::GetLex,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::GetLex,
                )
            })
        }

        #[expect(
            clippy::expect_used,
            reason = "Java requires localData constants for the lex item"
        )]
        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let multiname_index = ctx.operand(0);
            let resolution = resolve_lex_type(ctx, multiname_index);
            let constants = ctx
                .local_data
                .constants_avm2
                .as_ref()
                .expect("getlex requires constants in local data");
            ctx.stack.push_auto(
                crate::graph::item_arena::alloc_current(Box::new(GetLexAvm2Item::new(
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
                    multiname_index,
                    constants,
                    Some(crate::graph::item_arena::alloc_current(
                        resolution.type_item,
                    )),
                    Some(crate::graph::item_arena::alloc_current(
                        resolution.call_type,
                    )),
                    resolution.is_static,
                    &ctx.local_data.used_deobfuscations,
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

pub mod get_outer_scope_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.GetOuterScopeIns.java`.
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::model::global_avm2_item::GlobalAvm2Item;
    use crate::flash::abc::avm2::model::this_avm2_item::ThisAvm2Item;
    use crate::flash::abc::avm2::model::undefined_avm2_item::UndefinedAvm2Item;
    use crate::graph::dotted_chain::DottedChain;

    /// GetOuterScope instruction behavior (Java
    /// `GetOuterScopeIns`).
    pub struct GetOuterScopeIns;

    impl InsBehavior for GetOuterScopeIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::GetOuterScope,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::GetOuterScope,
                )
            })
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let index = ctx.operand(0);
            // Java `scopeStack.get(index)` throws
            // IndexOutOfBoundsException out of range; the
            // port degrades to undefined (see
            // `GetScopeObjectIns`).
            let Some(item) = ctx
                .scope_stack
                .items()
                .get(usize::try_from(index).unwrap_or(usize::MAX))
                .map(|item| item.clone_box())
            else {
                ctx.stack.push_auto(
                    crate::graph::item_arena::alloc_current(Box::new(UndefinedAvm2Item::new(
                        Some(ctx.ins_rc()),
                        ctx.line_start_instruction.clone(),
                    ))),
                    ctx.local_data,
                    crate::ir::Dialect::As3,
                );
                return;
            };
            if let Some(this_item) = item.as_any().downcast_ref::<ThisAvm2Item>()
                && this_item.class_name.as_ref() == Some(&DottedChain::from_parts(&["global"]))
            {
                ctx.stack.push_auto(
                    crate::graph::item_arena::alloc_current(Box::new(GlobalAvm2Item::new(
                        None, None,
                    ))),
                    ctx.local_data,
                    crate::ir::Dialect::As3,
                );
                return;
            }
            ctx.stack
                .push(crate::graph::item_arena::alloc_current(item));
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
            1
        }
    }
}
