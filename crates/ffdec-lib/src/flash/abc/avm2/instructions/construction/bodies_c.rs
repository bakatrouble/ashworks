// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped InsBehavior bodies (new_array_ins, new_catch_ins, new_class_ins, new_function_ins) — .
//! Each inline module is the former per-class file; enum dispatch in `behavior`.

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

    use crate::flash::abc::avm2::instructions::avm2_instructions::NewArray;
    use crate::flash::abc::avm2::instructions::instruction_set_at;
    use crate::flash::abc::avm2::model::new_array_avm2_item::NewArrayAvm2Item;
    use crate::flash::abc::avm2::model::null_avm2_item::NullAvm2Item;

    use crate::graph::graph_target_item::GraphTargetItem;
    use crate::graph::item_arena::ItemId;
    use crate::graph::item_arena::alloc_current;
    use crate::graph::model::pop_item::PopItem;
    use crate::graph::unit_arena::must_rc;

    /// NewArray instruction behavior (Java `NewArrayIns`).
    pub struct NewArrayIns;

    impl InsBehavior for NewArrayIns {
        fn definition(&self) -> InstructionDefinition {
            instruction_set_at(NewArray)
                .cloned()
                .unwrap_or_else(|| InstructionDefinition::unknown(NewArray))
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
            let mut args: Vec<ItemId> = Vec::new();
            let mut args_ir: Vec<crate::ir::ExprRef> = Vec::new();
            for _ in 0..arg_count.max(0) {
                let (item, item_ir) = ctx.pop_entry_required();
                // No PopItems in this loop (upstream comment).
                if must_rc(item).as_item::<PopItem>().is_some() {
                    let ins_rc = ctx.ins_rc();
                    let line = ctx.line_start_instruction.clone();
                    ctx.stack.push_auto(
                        alloc_current(Box::new(NullAvm2Item::new(Some(ins_rc), line))),
                        &ctx.local_data.shared,
                        &ctx.local_data.state,
                        crate::ir::Dialect::As3,
                    );
                    return;
                }
                args.insert(0, item);
                args_ir.insert(0, item_ir);
            }
            let old_item =
                NewArrayAvm2Item::new(Some(ctx.ins_rc()), ctx.line_start_instruction.clone(), args);
            let line = old_item.get_line();
            ctx.stack.push_ir(
                alloc_current(Box::new(old_item)),
                crate::ir::Expr::at(crate::ir::ExprKind::ArrayLit(args_ir), line),
            );
        }

        fn stack_pop_count(
            &self,
            ins: &Avm2Instruction,
            _abc: Option<&ash_abc_core::structured::Abc>,
        ) -> i32 {
            ins.operands.first().copied().unwrap_or(0)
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

pub mod new_catch_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.construction.NewCatchIns`.

    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::instructions::avm2_instructions::NewCatch;
    use crate::flash::abc::avm2::instructions::instruction_set_at;
    use crate::flash::abc::avm2::model::clauses::exception_avm2_item::ExceptionAvm2Item;
    use crate::graph::item_arena::alloc_current;

    /// NewCatch instruction behavior (Java `NewCatchIns`).
    pub struct NewCatchIns;

    impl InsBehavior for NewCatchIns {
        fn definition(&self) -> InstructionDefinition {
            instruction_set_at(NewCatch)
                .cloned()
                .unwrap_or_else(|| InstructionDefinition::unknown(NewCatch))
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let ex_info = usize::try_from(ctx.operand(0)).unwrap_or(0);
            // Java: localData.methodBody.exceptions[exInfo]
            // (panics upstream on a missing body/index; the
            // port expects the same precondition).
            let exception = crate::helpers::expect_some(
                ctx.method_body
                    .as_ref()
                    .and_then(|body| body.exceptions.get(ex_info).cloned()),
                "newcatch exception index in method body",
            );
            ctx.stack
                .push(alloc_current(Box::new(ExceptionAvm2Item::new(exception))));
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

pub mod new_class_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.construction.NewClassIns`.

    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::instructions::avm2_instructions::NewClass;
    use crate::flash::abc::avm2::instructions::instruction_set_at;
    use crate::flash::abc::avm2::model::unparsed_avm2_item::UnparsedAvm2Item;
    use crate::graph::item_arena::alloc_current;
    use crate::graph::item_arena::current_arena;
    use crate::graph::item_arena::with_item;
    use crate::graph::model::duplicate_source_item::DuplicateSourceItem;
    use crate::graph::model::set_temporary_item::SetTemporaryItem;
    use crate::graph::unit_arena::must_rc;

    /// NewClass instruction behavior (Java `NewClassIns`).
    pub struct NewClassIns;

    impl InsBehavior for NewClassIns {
        fn definition(&self) -> InstructionDefinition {
            instruction_set_at(NewClass)
                .cloned()
                .unwrap_or_else(|| InstructionDefinition::unknown(NewClass))
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let cls_index = ctx.operand(0);
            let obj = ctx.pop_required();

            let st_temp = {
                {
                    {
                        ctx.output.last().and_then(|id| {
                            current_arena().and_then(|arena| {
                                arena
                                    .borrow()
                                    .get(*id)
                                    .as_item::<SetTemporaryItem>()
                                    .map(|st| st.temp_index)
                            })
                        })
                    }
                }
            };
            if let Some(ds) = must_rc(obj).as_item::<DuplicateSourceItem>()
                && st_temp == Some(ds.temp_index)
            {
                ctx.output.pop();
                ctx.stack.move_to_stack(ctx.output);
            }

            // Java renders the base type through a
            // HighlightedTextWriter with a LocalData built
            // for clsIndex (LocalData.create); the port clones
            // the printing local data with class_index set.
            let mut local_data = ctx.local_data.clone();
            local_data.shared.class_index = cls_index;
            let base_type = with_item(obj, |item| {
                item.tokens(&local_data.shared, &local_data.state)
            })
            .unwrap_or_default()
            .render_as3();

            let class_name = ctx
                .local_data
                .shared
                .abc
                .as_deref()
                .and_then(|abc| {
                    abc.instances
                        .get(usize::try_from(cls_index).ok()?)
                        .map(|instance| instance.name)
                })
                .and_then(|name_index| {
                    let name_index = i32::try_from(name_index).ok()?;
                    ctx.local_data
                        .shared
                        .constants_avm2
                        .as_ref()
                        .map(|constants| {
                            constants.multiname_get_name(
                                name_index,
                                &ctx.local_data.state.used_deobfuscations,
                                &ctx.local_data.state.fully_qualified_names,
                                false,
                                true,
                            )
                        })
                })
                .unwrap_or_default();

            ctx.stack.push(alloc_current(Box::new(UnparsedAvm2Item::new(
                Some(ctx.ins_rc()),
                ctx.line_start_instruction.clone(),
                format!("\u{00a7}\u{00a7}newclass({class_name},{base_type})"),
            ))));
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

pub mod new_function_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.construction.NewFunctionIns`.

    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use std::rc::Rc;

    use crate::flash::abc::avm2::instructions::avm2_instructions::NewFunction;
    use crate::flash::abc::avm2::instructions::instruction_set_at;
    use crate::flash::abc::avm2::model::new_function_avm2_item::{
        NewFunctionAvm2Item, NewFunctionAvm2ItemInputs,
    };
    use crate::graph::item_arena::alloc_current;
    use crate::graph::scope_stack::ScopeStack;

    /// NewFunction instruction behavior (Java
    /// `NewFunctionIns`).
    pub struct NewFunctionIns;

    impl InsBehavior for NewFunctionIns {
        fn definition(&self) -> InstructionDefinition {
            instruction_set_at(NewFunction)
                .cloned()
                .unwrap_or_else(|| InstructionDefinition::unknown(NewFunction))
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let method_index = ctx.operand(0);
            // Java: new ScopeStack with scopeStack then
            // localScopeStack items added (shared there
            // and here: arena ids).
            let mut new_scope_stack = ScopeStack::allowing_empty();
            for item in ctx.scope_stack.items_ids() {
                new_scope_stack.push(item);
            }
            for item in ctx.local_scope_stack.items_ids() {
                new_scope_stack.push(item);
            }
            let abc = crate::helpers::expect_some(
                ctx.local_data.shared.abc.clone(),
                "newfunction requires abc in local data",
            );
            ctx.stack.push_auto(
                alloc_current(Box::new(NewFunctionAvm2Item::new(
                    method_index,
                    Some(Rc::new(new_scope_stack)),
                    &NewFunctionAvm2ItemInputs {
                        instruction: Some(ctx.ins_rc()),
                        line_start_ins: ctx.line_start_instruction.clone(),
                        function_name: String::new(),
                        path: ctx.path.to_string(),
                        is_static: false,
                        script_index: ctx.local_data.shared.script_index,
                        class_index: ctx.local_data.shared.class_index,
                        abc,
                    },
                ))),
                &ctx.local_data.shared,
                &ctx.local_data.state,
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
