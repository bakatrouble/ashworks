// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped InsBehavior bodies (construct_prop_ins, construct_super_ins, new_activation_ins) — .
//! Each inline module is the former per-class file; enum dispatch in `behavior`.

pub mod construct_prop_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.construction.ConstructPropIns`.

    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::instructions::construction::construct_ins::walk_xml;
    use crate::flash::abc::avm2::instructions::ins_behavior::{
        multiname_required_stack_size_abc, resolve_multiname_translate,
    };
    use crate::flash::abc::avm2::model::construct_prop_avm2_item::ConstructPropAvm2Item;
    use crate::flash::abc::avm2::model::find_property_avm2_item::FindPropertyAvm2Item;
    use crate::flash::abc::avm2::model::reg_exp_avm2_item::RegExpAvm2Item;
    use crate::flash::abc::avm2::model::string_avm2_item::StringAvm2Item;
    use crate::flash::abc::avm2::model::xml_avm2_item::XmlAvm2Item;

    /// ConstructProp instruction behavior (Java
    /// `ConstructPropIns`).
    pub struct ConstructPropIns;

    impl InsBehavior for ConstructPropIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::ConstructProp,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::ConstructProp,
                )
            })
        }

        // Java execute body is commented out upstream and
        // returns false (trait default ports it).

        #[expect(
            clippy::too_many_lines,
            reason = "Java translate body ported as written"
        )]
        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let multiname_index = ctx.operand(0);
            let arg_count = ctx.checked_arg_count(ctx.operand(1));
            let mut args: Vec<crate::graph::item_arena::ItemId> = Vec::new();
            for _ in 0..arg_count.max(0) {
                {
                    let (item, _item_ir) = ctx.pop_entry_required();
                    args.insert(0, item);
                }
            }
            let mut multiname = resolve_multiname_translate(ctx, true, multiname_index);
            let (obj, _obj_ir) = ctx.pop_entry_required();

            if let Some(abc) = ctx.local_data.abc.as_ref()
                && multiname.is_xml(
                    abc,
                    &ctx.local_data.local_reg_names,
                    &ctx.local_data.fully_qualified_names,
                    &ctx.local_data.seen_methods,
                )
                && args.len() == 1
            {
                let mut xml_lines = Vec::new();
                let arg0_rc = crate::graph::unit_arena::must_rc(args[0]);
                if walk_xml(&**arg0_rc, &mut xml_lines) {
                    ctx.stack.push_auto(
                        crate::graph::item_arena::alloc_current(Box::new(XmlAvm2Item::new(
                            Some(ctx.ins_rc()),
                            ctx.line_start_instruction.clone(),
                            xml_lines,
                        ))),
                        ctx.local_data,
                        crate::ir::Dialect::As3,
                    );
                    return;
                }
            }
            let is_reg_exp = ctx.local_data.abc.as_ref().is_some_and(|abc| {
                multiname.is_top_level(
                    "RegExp",
                    abc,
                    &ctx.local_data.local_reg_names,
                    &ctx.local_data.fully_qualified_names,
                    &ctx.local_data.seen_methods,
                )
            });
            if is_reg_exp
                && !args.is_empty()
                && crate::graph::item_arena::with_item(args[0], |i| {
                    i.as_any().downcast_ref::<StringAvm2Item>().is_some()
                })
                .unwrap_or_default()
                && (args.len() == 1
                    || (args.len() == 2
                        && crate::graph::item_arena::with_item(args[1], |i| {
                            i.as_any().downcast_ref::<StringAvm2Item>().is_some()
                        })
                        .unwrap_or_default()))
            {
                let pattern = crate::graph::item_arena::with_item(args[0], |i| {
                    i.as_any()
                        .downcast_ref::<StringAvm2Item>()
                        .map_or_else(String::new, |item| item.value.clone())
                })
                .unwrap_or_default();
                let modifiers = if args.len() == 2 {
                    crate::graph::item_arena::with_item(args[1], |i| {
                        i.as_any()
                            .downcast_ref::<StringAvm2Item>()
                            .map_or_else(String::new, |item| item.value.clone())
                    })
                    .unwrap_or_default()
                } else {
                    String::new()
                };
                ctx.stack.push_auto(
                    crate::graph::item_arena::alloc_current(Box::new(RegExpAvm2Item::new(
                        pattern,
                        modifiers,
                        Some(ctx.ins_rc()),
                        ctx.line_start_instruction.clone(),
                    ))),
                    ctx.local_data,
                    crate::ir::Dialect::As3,
                );
                return;
            }

            let resolution = crate::flash::abc::avm2::instructions::other::get_property_ins::resolve_property_type(
                    ctx,
                    &**crate::graph::unit_arena::must_rc(obj),
                    &multiname,
                );
            let (is_static, type_item) = (resolution.is_static, Some(resolution.type_item));

            if crate::graph::unit_arena::must_rc(obj)
                .as_any()
                .downcast_ref::<FindPropertyAvm2Item>()
                .is_some()
            {
                multiname.property = false;
            }
            ctx.stack.push_auto(
                crate::graph::item_arena::alloc_current(Box::new(ConstructPropAvm2Item::new(
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
                    crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(
                        obj,
                    )),
                    crate::graph::item_arena::alloc_current(Box::new(multiname)),
                    args,
                    type_item.map(crate::graph::item_arena::alloc_current),
                    is_static,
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
            ins.operands.get(1).copied().unwrap_or(0) + 1 + multiname_extra(abc, multiname_index)
        }

        fn stack_push_count(
            &self,
            _ins: &Avm2Instruction,
            _abc: Option<&ash_abc_core::structured::Abc>,
        ) -> i32 {
            1
        }
    }

    fn multiname_extra(abc: Option<&ash_abc_core::structured::Abc>, multiname_index: i32) -> i32 {
        match abc {
            Some(abc) => multiname_required_stack_size_abc(abc, multiname_index),
            None => 0,
        }
    }
}

pub mod construct_super_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.construction.ConstructSuperIns`.

    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::model::construct_super_avm2_item::ConstructSuperAvm2Item;

    /// ConstructSuper instruction behavior (Java
    /// `ConstructSuperIns`).
    pub struct ConstructSuperIns;

    impl InsBehavior for ConstructSuperIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::ConstructSuper,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::ConstructSuper,
                )
            })
        }

        fn is_not_compile_time_supported(&self) -> bool {
            true
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let arg_count = ctx.checked_arg_count(ctx.operand(0));
            let mut args: Vec<crate::graph::item_arena::ItemId> = Vec::new();
            for _ in 0..arg_count.max(0) {
                {
                    let (item, _item_ir) = ctx.pop_entry_required();
                    args.insert(0, item);
                }
            }
            let (obj, _obj_ir) = ctx.pop_entry_required();
            ctx.stack
                .add_to_output(Box::new(ConstructSuperAvm2Item::new(
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
                    crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(
                        obj,
                    )),
                    args,
                )));
        }

        fn execute(
            &self,
            lda: &mut LocalDataArea,
            constants: &Avm2ConstantPool,
            ins: &Avm2Instruction,
        ) -> Result<bool, Avm2ExecutionException> {
            // Java pops via `passArguments.set(i, pop())`
            // (throws IndexOutOfBoundsException when
            // argCount > 0, as in ConstructIns) then pops the
            // object and pushes nothing. Pops are preserved;
            // the executed flag mirrors the no-throw path.
            let arg_count = ins.get_param_as_long(constants, 0);
            for _ in 0..arg_count.max(0) {
                lda.operand_stack.pop();
            }
            lda.operand_stack.pop();
            Ok(arg_count == 0)
        }

        fn stack_pop_count(
            &self,
            ins: &Avm2Instruction,
            _abc: Option<&ash_abc_core::structured::Abc>,
        ) -> i32 {
            ins.operands.first().copied().unwrap_or(0) + 1
        }
    }
}

pub mod new_activation_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.construction.NewActivationIns`.

    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::model::new_activation_avm2_item::NewActivationAvm2Item;

    /// NewActivation instruction behavior (Java
    /// `NewActivationIns`).
    pub struct NewActivationIns;

    impl InsBehavior for NewActivationIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::NewActivation,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::NewActivation,
                )
            })
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            ctx.stack
                .push(crate::graph::item_arena::alloc_current(Box::new(
                    NewActivationAvm2Item::new(
                        Some(ctx.ins_rc()),
                        ctx.line_start_instruction.clone(),
                    ),
                )));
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
