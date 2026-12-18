// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped InsBehavior bodies (construct_prop_ins, construct_super_ins, new_activation_ins, new_array_ins) — FLEX-264 S5.
//! Each inline module is the former `construction::<name>` file, bodies verbatim
//! with `super::` paths rewritten absolute. Enum dispatch in `behavior`.

pub mod construct_prop_ins {
    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.construction.ConstructPropIns`.

    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::instructions::ins_behavior::{
        multiname_required_stack_size_abc, resolve_multiname_translate,
    };
    use crate::flash::abc::avm2::model::construct_prop_avm2_item::ConstructPropAvm2Item;
    use crate::flash::abc::avm2::model::find_property_avm2_item::FindPropertyAvm2Item;
    use crate::flash::abc::avm2::model::reg_exp_avm2_item::RegExpAvm2Item;
    use crate::flash::abc::avm2::model::string_avm2_item::StringAvm2Item;
    use crate::flash::abc::avm2::model::xml_avm2_item::XmlAvm2Item;
    use crate::graph::graph_target_item::GraphTargetItem;

    use crate::flash::abc::avm2::instructions::construction::construct_ins::walk_xml;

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

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let multiname_index = ctx.operand(0);
            let arg_count = ctx.checked_arg_count(ctx.operand(1));
            let mut args: Vec<Box<dyn GraphTargetItem>> = Vec::new();
            for _ in 0..arg_count.max(0) {
                args.insert(0, ctx.pop_required());
            }
            let mut multiname = resolve_multiname_translate(ctx, true, multiname_index);
            let obj = ctx.pop_required();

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
                if walk_xml(args[0].as_ref(), &mut xml_lines) {
                    ctx.stack.push(Box::new(XmlAvm2Item::new(
                        Some(ctx.ins_rc()),
                        ctx.line_start_instruction.clone(),
                        xml_lines,
                    )));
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
                && args[0].as_any().downcast_ref::<StringAvm2Item>().is_some()
                && (args.len() == 1
                    || (args.len() == 2
                        && args[1].as_any().downcast_ref::<StringAvm2Item>().is_some()))
            {
                let pattern = args[0]
                    .as_any()
                    .downcast_ref::<StringAvm2Item>()
                    .map_or_else(String::new, |item| item.value.clone());
                let modifiers = if args.len() == 2 {
                    args[1]
                        .as_any()
                        .downcast_ref::<StringAvm2Item>()
                        .map_or_else(String::new, |item| item.value.clone())
                } else {
                    String::new()
                };
                ctx.stack.push(Box::new(RegExpAvm2Item::new(
                    pattern,
                    modifiers,
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
                )));
                return;
            }

            let resolution = crate::flash::abc::avm2::instructions::other::get_property_ins::resolve_property_type(
                ctx,
                obj.as_ref(),
                &multiname,
            );
            let (is_static, type_item) = (resolution.is_static, Some(resolution.type_item));

            if obj
                .as_any()
                .downcast_ref::<FindPropertyAvm2Item>()
                .is_some()
            {
                multiname.property = false;
            }
            ctx.stack.push(Box::new(ConstructPropAvm2Item::new(
                Some(ctx.ins_rc()),
                ctx.line_start_instruction.clone(),
                obj,
                Box::new(multiname),
                args,
                type_item,
                is_static,
            )));
        }

        fn stack_pop_count(
            &self,
            ins: &Avm2Instruction,
            abc: Option<&abc::structured::Abc>,
        ) -> i32 {
            let multiname_index = ins.operands.first().copied().unwrap_or(0);
            ins.operands.get(1).copied().unwrap_or(0) + 1 + multiname_extra(abc, multiname_index)
        }

        fn stack_push_count(
            &self,
            _ins: &Avm2Instruction,
            _abc: Option<&abc::structured::Abc>,
        ) -> i32 {
            1
        }
    }

    fn multiname_extra(abc: Option<&abc::structured::Abc>, multiname_index: i32) -> i32 {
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
    use crate::graph::graph_target_item::GraphTargetItem;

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
            let mut args: Vec<Box<dyn GraphTargetItem>> = Vec::new();
            for _ in 0..arg_count.max(0) {
                args.insert(0, ctx.pop_required());
            }
            let obj = ctx.pop_required();
            ctx.stack
                .add_to_output(Box::new(ConstructSuperAvm2Item::new(
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
                    obj,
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
            _abc: Option<&abc::structured::Abc>,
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
            ctx.stack.push(Box::new(NewActivationAvm2Item::new(
                Some(ctx.ins_rc()),
                ctx.line_start_instruction.clone(),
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

pub mod new_array_ins {
    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.construction.NewArrayIns`.

    use crate::flash::EcmaValue;
    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;
    use crate::flash::ecma::array_type::ArrayType;

    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::model::new_array_avm2_item::NewArrayAvm2Item;
    use crate::flash::abc::avm2::model::null_avm2_item::NullAvm2Item;
    use crate::graph::graph_target_item::GraphTargetItem;
    use crate::graph::model::pop_item::PopItem;

    /// NewArray instruction behavior (Java `NewArrayIns`).
    pub struct NewArrayIns;

    impl InsBehavior for NewArrayIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::NewArray,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::NewArray,
                )
            })
        }

        fn execute(
            &self,
            lda: &mut LocalDataArea,
            _constants: &Avm2ConstantPool,
            ins: &Avm2Instruction,
        ) -> Result<bool, Avm2ExecutionException> {
            // Java NewArrayIns.execute: 0 args pushes
            // EMPTY_ARRAY (6e-112); other counts report
            // not-executed upstream (`//TODO: moar`).
            if ins.operands.first().copied().unwrap_or(0) == 0 {
                lda.operand_stack
                    .push(EcmaValue::Array(ArrayType::empty_array()));
                return Ok(true);
            }
            Ok(false)
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let arg_count = ctx.checked_arg_count(ctx.operand(0));
            let mut args: Vec<Box<dyn GraphTargetItem>> = Vec::new();
            for _ in 0..arg_count.max(0) {
                let item = ctx.pop_required();
                // No PopItems in this loop (upstream comment).
                if item.as_any().downcast_ref::<PopItem>().is_some() {
                    let ins_rc = ctx.ins_rc();
                    let line = ctx.line_start_instruction.clone();
                    ctx.stack
                        .push(Box::new(NullAvm2Item::new(Some(ins_rc), line)));
                    return;
                }
                args.insert(0, item);
            }
            ctx.stack.push(Box::new(NewArrayAvm2Item::new(
                Some(ctx.ins_rc()),
                ctx.line_start_instruction.clone(),
                args,
            )));
        }

        fn stack_pop_count(
            &self,
            ins: &Avm2Instruction,
            _abc: Option<&abc::structured::Abc>,
        ) -> i32 {
            ins.operands.first().copied().unwrap_or(0)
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
