// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped InsBehavior bodies (swap_ins) — .
//! Each inline module is the former per-class file; enum dispatch in `behavior`.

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
            let (o1, o1_ir) = ctx.pop_entry_required();
            let (o2, o2_ir) = ctx.pop_entry_required();
            let ins_rc: Rc<Avm2Instruction> = ctx.ins_rc();
            let line_start = ctx
                .line_start_instruction
                .clone()
                .map(|ins| crate::graph::unit_arena::alloc_source_current(ins));
            let simple_or_escape = |item: &dyn crate::graph::graph_target_item::GraphTargetItem| {
                (item.is_simple_value()
                        && item.as_any().downcast_ref::<crate::graph::model::duplicate_item::DuplicateItem>().is_none())
                        || item.as_any().downcast_ref::<crate::flash::abc::avm2::model::escape_x_attr_avm2_item::EscapeXAttrAvm2Item>().is_some()
            };
            let both_exceptions = crate::graph::unit_arena::must_rc(o1).as_any().downcast_ref::<crate::flash::abc::avm2::model::clauses::exception_avm2_item::ExceptionAvm2Item>().is_some()
                    && crate::graph::unit_arena::must_rc(o2).as_any().downcast_ref::<crate::flash::abc::avm2::model::clauses::exception_avm2_item::ExceptionAvm2Item>().is_some();
            if both_exceptions
                || (simple_or_escape(&**crate::graph::unit_arena::must_rc(o1))
                    && simple_or_escape(&**crate::graph::unit_arena::must_rc(o2)))
            {
                crate::graph::item_arena::with_item_mut(o1, |item| {
                    item.base_mut().more_src.push(
                        crate::graph::graph_source_item_pos::GraphSourceItemPos::new(
                            crate::graph::unit_arena::alloc_source_current(ins_rc.clone()),
                            0,
                        ),
                    );
                });
                crate::graph::item_arena::with_item_mut(o2, |item| {
                    item.base_mut().more_src.push(
                        crate::graph::graph_source_item_pos::GraphSourceItemPos::new(
                            crate::graph::unit_arena::alloc_source_current(ins_rc.clone()),
                            0,
                        ),
                    );
                });
                ctx.stack.push_ir(
                    crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(o1)),
                    o1_ir.clone(),
                );
                ctx.stack.push_ir(
                    crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(o2)),
                    o2_ir.clone(),
                );
                return;
            }
            if crate::graph::unit_arena::must_rc(o2).as_any()
                    .downcast_ref::<crate::graph::model::temporary_item::TemporaryItem>()
                    .is_some()
                    || crate::graph::unit_arena::must_rc(o2).as_any()
                        .downcast_ref::<crate::graph::model::duplicate_item::DuplicateItem>()
                        .is_some()
                    || crate::graph::unit_arena::must_rc(o2).as_any()
                        .downcast_ref::<crate::graph::model::duplicate_source_item::DuplicateSourceItem>()
                        .is_some()
                {
                    ctx.stack.push_ir(crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(o1)), o1_ir);
                    ctx.stack.push_ir(crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(o2)), o2_ir);
                    return;
                }
            *ctx.max_temp_index += 1;
            let temp = *ctx.max_temp_index;
            ctx.stack.finish_block(ctx.output);
            ctx.stack.add_to_output(Box::new(crate::graph::model::set_temporary_item::SetTemporaryItem::new(
                    Some(crate::flash::abc::avm2::graph::avm2_graph_target_dialect::Avm2GraphTargetDialect::instance()),
                    Some(crate::graph::unit_arena::alloc_source_current(ins_rc.clone())),
                    line_start,
                    crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(o2)),
                    temp,
                    "swap",
                    1,
                )));
            let swap_line =
                crate::graph::item_arena::with_item(o2, |item| item.get_line()).unwrap_or_default();
            ctx.stack.push_ir(
                crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(o1)),
                o1_ir,
            );
            ctx.stack.push_ir(
                crate::graph::item_arena::alloc_current(Box::new(crate::graph::model::temporary_item::TemporaryItem::new(
                    Some(crate::flash::abc::avm2::graph::avm2_graph_target_dialect::Avm2GraphTargetDialect::instance()),
                    Some(crate::graph::unit_arena::alloc_source_current(ins_rc)),
                    line_start,
                    crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(o2)),
                    temp,
                ))),
                crate::ir::Expr::at(
                    crate::ir::ExprKind::Temp {
                        index: temp,
                        value: Some(o2_ir),
                        dup_src: false,
                        dup: false,
                        set: false,
                        declaration: false,
                    },
                    swap_line,
                ),
            );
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
            _abc: Option<&ash_abc_core::structured::Abc>,
        ) -> i32 {
            2
        }

        fn stack_push_count(
            &self,
            _ins: &Avm2Instruction,
            _abc: Option<&ash_abc_core::structured::Abc>,
        ) -> i32 {
            2
        }
    }
}
