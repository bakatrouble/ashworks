// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped InsBehavior bodies (push_undefined_ins, push_with_ins, swap_ins) — FLEX-264 S5.
//! Each inline module is the former `stack::<name>` file, bodies verbatim
//! with `super::` paths rewritten absolute. Enum dispatch in `behavior`.

pub mod push_undefined_ins {
    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.stack.PushUndefinedIns`.

    use crate::flash::EcmaValue;
    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::model::undefined_avm2_item::UndefinedAvm2Item;

    /// Push-undefined instruction behavior (Java `PushUndefinedIns`).
    pub struct PushUndefinedIns;

    impl InsBehavior for PushUndefinedIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::PushUndefined,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::PushUndefined,
                )
            })
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            ctx.stack.push(Box::new(UndefinedAvm2Item::new(
                Some(ctx.ins_rc()),
                ctx.line_start_instruction.clone(),
            )));
        }

        fn execute(
            &self,
            lda: &mut LocalDataArea,
            _constants: &Avm2ConstantPool,
            _ins: &Avm2Instruction,
        ) -> Result<bool, Avm2ExecutionException> {
            lda.operand_stack.push(EcmaValue::Undefined);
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
}

pub mod push_with_ins {
    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.stack.PushWithIns`.

    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::model::with_avm2_item::WithAvm2Item;
    use crate::flash::abc::avm2::model::with_object_avm2_item::WithObjectAvm2Item;

    /// Push-with instruction behavior (Java `PushWithIns`).
    pub struct PushWithIns;

    impl InsBehavior for PushWithIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::PushWith,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::PushWith,
                )
            })
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let value = ctx.pop_required();
            let with_object = Box::new(WithObjectAvm2Item::new(
                Some(ctx.ins_rc()),
                ctx.line_start_instruction.clone(),
                value.clone_box(),
            ));
            ctx.local_scope_stack.push(with_object);
            ctx.stack.add_to_output(Box::new(WithAvm2Item::new(
                Some(ctx.ins_rc()),
                ctx.line_start_instruction.clone(),
                value,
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
            0
        }

        fn scope_stack_delta(
            &self,
            _ins: &Avm2Instruction,
            _abc: Option<&abc::structured::Abc>,
        ) -> i32 {
            1
        }
    }
}

pub mod swap_ins {
    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.stack.SwapIns`.

    use std::rc::Rc;

    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::{
        InsBehavior, InsTranslateCtx, pop_operand,
    };

    /// Swap instruction behavior (Java reuses item objects; the port clones where ownership requires) (Java `SwapIns`).
    pub struct SwapIns;

    impl InsBehavior for SwapIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::Swap,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::Swap,
                )
            })
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let o1 = ctx.pop_required();
            let o2 = ctx.pop_required();
            let ins_rc: Rc<Avm2Instruction> = ctx.ins_rc();
            let line_start = ctx
                .line_start_instruction
                .clone()
                .map(|ins| ins as Rc<dyn crate::graph::graph_source_item::GraphSourceItem>);
            let simple_or_escape = |item: &dyn crate::graph::graph_target_item::GraphTargetItem| {
                (item.is_simple_value()
                    && item.as_any().downcast_ref::<crate::graph::model::duplicate_item::DuplicateItem>().is_none())
                    || item.as_any().downcast_ref::<crate::flash::abc::avm2::model::escape_x_attr_avm2_item::EscapeXAttrAvm2Item>().is_some()
            };
            let both_exceptions = o1.as_any().downcast_ref::<crate::flash::abc::avm2::model::clauses::exception_avm2_item::ExceptionAvm2Item>().is_some()
                && o2.as_any().downcast_ref::<crate::flash::abc::avm2::model::clauses::exception_avm2_item::ExceptionAvm2Item>().is_some();
            if both_exceptions || (simple_or_escape(o1.as_ref()) && simple_or_escape(o2.as_ref())) {
                let mut o1 = o1;
                let mut o2 = o2;
                o1.base_mut().more_src.push(
                    crate::graph::graph_source_item_pos::GraphSourceItemPos::new(
                        ins_rc.clone() as Rc<dyn crate::graph::graph_source_item::GraphSourceItem>,
                        0,
                    ),
                );
                o2.base_mut().more_src.push(
                    crate::graph::graph_source_item_pos::GraphSourceItemPos::new(
                        ins_rc.clone() as Rc<dyn crate::graph::graph_source_item::GraphSourceItem>,
                        0,
                    ),
                );
                ctx.stack.push(o1);
                ctx.stack.push(o2);
                return;
            }
            if o2
                .as_any()
                .downcast_ref::<crate::graph::model::temporary_item::TemporaryItem>()
                .is_some()
                || o2
                    .as_any()
                    .downcast_ref::<crate::graph::model::duplicate_item::DuplicateItem>()
                    .is_some()
                || o2
                    .as_any()
                    .downcast_ref::<crate::graph::model::duplicate_source_item::DuplicateSourceItem>()
                    .is_some()
            {
                ctx.stack.push(o1);
                ctx.stack.push(o2);
                return;
            }
            *ctx.max_temp_index += 1;
            let temp = *ctx.max_temp_index;
            ctx.stack.finish_block(ctx.output);
            ctx.stack.add_to_output(Box::new(crate::graph::model::set_temporary_item::SetTemporaryItem::new(
                Some(crate::flash::abc::avm2::graph::avm2_graph_target_dialect::Avm2GraphTargetDialect::instance()),
                Some(ins_rc.clone()),
                line_start.clone(),
                o2.clone_box(),
                temp,
                "swap",
                1,
            )));
            ctx.stack.push(o1);
            ctx.stack.push(Box::new(crate::graph::model::temporary_item::TemporaryItem::new(
                Some(crate::flash::abc::avm2::graph::avm2_graph_target_dialect::Avm2GraphTargetDialect::instance()),
                Some(ins_rc),
                line_start,
                o2,
                temp,
            )));
            ctx.stack.finish_block(ctx.output);
        }

        fn execute(
            &self,
            lda: &mut LocalDataArea,
            _constants: &Avm2ConstantPool,
            _ins: &Avm2Instruction,
        ) -> Result<bool, Avm2ExecutionException> {
            let obj1 = pop_operand(lda);
            let obj2 = pop_operand(lda);
            lda.operand_stack.push(obj1);
            lda.operand_stack.push(obj2);
            Ok(true)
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
            2
        }
    }
}
