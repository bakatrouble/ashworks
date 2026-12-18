// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped InsBehavior bodies (dup_ins, pop_ins, pop_scope_ins, push_byte_ins) — FLEX-264 S5.
//! Each inline module is the former per-class file; enum dispatch in `behavior`.

pub mod dup_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.stack.DupIns`.

    use std::rc::Rc;

    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::{
        InsBehavior, InsTranslateCtx, pop_operand,
    };

    /// Dup instruction behavior (Java pushes the same item object twice; the port clones, per the port-wide clone limitation) (Java `DupIns`).
    pub struct DupIns;

    impl InsBehavior for DupIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::Dup,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::Dup,
                )
            })
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let value = ctx.pop_required();
            let ins_rc: Rc<Avm2Instruction> = ctx.ins_rc();
            let line_start = ctx
                .line_start_instruction
                .clone()
                .map(|ins| ins as Rc<dyn crate::graph::graph_source_item::GraphSourceItem>);
            // Java `temp` variable: 0 for the activation/exception
            // branch, the newly allocated temp index otherwise; the
            // trailing DuplicateItem carries it (DupIns.java
            // translate). Passing 0 unconditionally made the item
            // render `§§dup(<whole subtree>)` on every dup use
            // (FLEX-250 exponential rendering).
            let mut temp_index = 0;
            if value.is_simple_value() {
                ctx.stack.push(value.clone_box());
                ctx.stack.push(value);
                return;
            }
            if value.as_any().downcast_ref::<crate::flash::abc::avm2::model::new_activation_avm2_item::NewActivationAvm2Item>().is_some()
                    || value.as_any().downcast_ref::<crate::flash::abc::avm2::model::clauses::exception_avm2_item::ExceptionAvm2Item>().is_some()
                {
                    ctx.stack.push(value.clone_box());
                } else if let Some(temp) = crate::graph::model::has_temp_index::temp_index_of(value.as_ref()) {
                    for command in ctx.output.iter_mut().rev() {
                        if let Some(set_temp) = command.as_any_mut().downcast_mut::<crate::graph::model::set_temporary_item::SetTemporaryItem>()
                            && set_temp.temp_index == temp
                        {
                            set_temp.ref_count += 1;
                            break;
                        }
                    }
                    ctx.stack.push(value.clone_box());
                    ctx.stack.push(Box::new(crate::graph::model::duplicate_item::DuplicateItem::new(
                        Some(crate::flash::abc::avm2::graph::avm2_graph_target_dialect::Avm2GraphTargetDialect::instance()),
                        Some(ins_rc.clone()),
                        line_start.clone(),
                        value,
                        temp,
                    )));
                    return;
                } else {
                    *ctx.max_temp_index += 1;
                    temp_index = *ctx.max_temp_index;
                    let temp = temp_index;
                    ctx.stack.finish_block(ctx.output);
                    ctx.stack.add_to_output(Box::new(crate::graph::model::set_temporary_item::SetTemporaryItem::new(
                        Some(crate::flash::abc::avm2::graph::avm2_graph_target_dialect::Avm2GraphTargetDialect::instance()),
                        Some(ins_rc.clone()),
                        line_start.clone(),
                        value.clone_box(),
                        temp,
                        "dup",
                        2,
                    )));
                    ctx.stack.finish_block(ctx.output);
                    ctx.stack.push(Box::new(crate::graph::model::duplicate_source_item::DuplicateSourceItem::new(
                        Some(crate::flash::abc::avm2::graph::avm2_graph_target_dialect::Avm2GraphTargetDialect::instance()),
                        Some(ins_rc.clone()),
                        line_start.clone(),
                        value.clone_box(),
                        temp,
                    )));
                }
            ctx.stack.push(Box::new(crate::graph::model::duplicate_item::DuplicateItem::new(
                    Some(crate::flash::abc::avm2::graph::avm2_graph_target_dialect::Avm2GraphTargetDialect::instance()),
                    Some(ins_rc),
                    line_start,
                    value,
                    temp_index,
                )));
        }

        fn execute(
            &self,
            lda: &mut LocalDataArea,
            _constants: &Avm2ConstantPool,
            _ins: &Avm2Instruction,
        ) -> Result<bool, Avm2ExecutionException> {
            let obj = pop_operand(lda);
            lda.operand_stack.push(obj.clone());
            lda.operand_stack.push(obj);
            Ok(true)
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
            2
        }
    }
}

pub mod pop_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.stack.PopIns`.

    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::{
        InsBehavior, InsTranslateCtx, pop_operand,
    };

    /// Pop instruction behavior (Java `PopIns`).
    pub struct PopIns;

    impl InsBehavior for PopIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::Pop,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::Pop,
                )
            })
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let top = ctx.pop_required();
            let any = top.as_any();
            if any.downcast_ref::<crate::graph::model::any_item::AnyItem>().is_some()
                    || any.downcast_ref::<crate::graph::mark_item::MarkItem>().is_some()
                    || any.downcast_ref::<crate::flash::abc::avm2::model::find_property_avm2_item::FindPropertyAvm2Item>().is_some()
                {
                    return;
                }
            ctx.stack.add_to_output(top);
        }

        fn execute(
            &self,
            lda: &mut LocalDataArea,
            _constants: &Avm2ConstantPool,
            _ins: &Avm2Instruction,
        ) -> Result<bool, Avm2ExecutionException> {
            let _ = pop_operand(lda);
            Ok(true)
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
            0
        }
    }
}

pub mod pop_scope_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.stack.PopScopeIns`.

    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::model::with_end_avm2_item::WithEndAvm2Item;
    use crate::flash::abc::avm2::model::with_object_avm2_item::WithObjectAvm2Item;

    /// Pop-scope instruction behavior (Java `PopScopeIns`).
    pub struct PopScopeIns;

    impl InsBehavior for PopScopeIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::PopScope,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::PopScope,
                )
            })
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let Some(scope) = ctx.local_scope_stack.pop() else {
                return;
            };
            if let Some(with_object) = scope.as_any().downcast_ref::<WithObjectAvm2Item>() {
                let inner_scope = with_object.scope.clone_box();
                ctx.stack.add_to_output(Box::new(WithEndAvm2Item::new(
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
                    inner_scope,
                )));
            }
        }

        fn execute(
            &self,
            lda: &mut LocalDataArea,
            _constants: &Avm2ConstantPool,
            _ins: &Avm2Instruction,
        ) -> Result<bool, Avm2ExecutionException> {
            lda.scope_stack.pop();
            Ok(true)
        }

        fn stack_pop_count(
            &self,
            _ins: &Avm2Instruction,
            _abc: Option<&abc::structured::Abc>,
        ) -> i32 {
            0
        }

        fn stack_push_count(
            &self,
            _ins: &Avm2Instruction,
            _abc: Option<&abc::structured::Abc>,
        ) -> i32 {
            0
        }

        fn scope_stack_delta(
            &self,
            _ins: &Avm2Instruction,
            _abc: Option<&abc::structured::Abc>,
        ) -> i32 {
            -1
        }
    }
}

pub mod push_byte_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.stack.PushByteIns`.

    use crate::flash::EcmaValue;
    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;

    /// Push-byte instruction behavior (Java `PushByteIns`).
    pub struct PushByteIns;

    impl InsBehavior for PushByteIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::PushByte,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::PushByte,
                )
            })
        }

        #[allow(
            clippy::cast_possible_truncation,
            reason = "Java (byte)/(short) operand casts sign-extend the low bits"
        )]
        fn translate(&self, ctx: &mut InsTranslateCtx) {
            ctx.stack.push_auto(
                Box::new(IntegerValueAvm2Item::new(
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
                    i32::from(ctx.operand(0) as i8),
                )),
                ctx.local_data,
                crate::ir::Dialect::As3,
            );
        }

        fn execute(
            &self,
            lda: &mut LocalDataArea,
            _constants: &Avm2ConstantPool,
            ins: &Avm2Instruction,
        ) -> Result<bool, Avm2ExecutionException> {
            #[allow(
                clippy::cast_possible_truncation,
                clippy::cast_possible_wrap,
                reason = "Java (byte) operand sign-extends"
            )]
            let value = ins.operands.first().copied().unwrap_or(0) as i8;
            lda.operand_stack.push(EcmaValue::Number(f64::from(value)));
            Ok(true)
        }

        fn stack_pop_count(
            &self,
            _ins: &Avm2Instruction,
            _abc: Option<&abc::structured::Abc>,
        ) -> i32 {
            0
        }

        fn stack_push_count(
            &self,
            _ins: &Avm2Instruction,
            _abc: Option<&abc::structured::Abc>,
        ) -> i32 {
            1
        }
    }

    impl crate::flash::abc::avm2::instructions::stack::push_integer_type_ins::PushIntegerTypeIns
        for PushByteIns
    {
    }
}
