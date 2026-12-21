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

/// Temp/duplicate IR for a dup push (S3 dual-carry).
fn temp_ir(
    index: i32,
    value: crate::ir::ExprRef,
    dup_src: bool,
    dup: bool,
    line: i32,
) -> crate::ir::ExprRef {
    crate::ir::Expr::at(
        crate::ir::ExprKind::Temp {
            index,
            value: Some(value),
            dup_src,
            dup,
            set: false,
            declaration: false,
        },
        line,
    )
}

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

    #[expect(
        clippy::too_many_lines,
        reason = "Java translate body ported as written"
    )]
    fn translate(&self, ctx: &mut InsTranslateCtx) {
        // S3 dual-carry: the operand's IR is recorded
        // once here and Rc-shared into every push below
        // (Java aliasing; clone_box only for the old
        // transitional items).
        let (value, value_ir) = ctx.pop_entry_required();
        let dup_line =
            crate::graph::item_arena::with_item(value, |item| item.get_line()).unwrap_or_default();
        let ins_rc: Rc<Avm2Instruction> = ctx.ins_rc();
        let line_start = ctx
            .line_start_instruction
            .clone()
            .map(|ins| crate::graph::unit_arena::alloc_source_current(ins));
        // Java `temp` variable: 0 for the activation/exception
        // branch, the newly allocated temp index otherwise; the
        // trailing DuplicateItem carries it (DupIns.java
        // translate). Passing 0 unconditionally made the item
        // render `§§dup(<whole subtree>)` on every dup use
        // (exponential rendering).
        let mut temp_index = 0;
        if crate::graph::item_arena::with_item(value, |item| item.is_simple_value())
            .unwrap_or_default()
        {
            ctx.stack.push_ir(
                crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(value)),
                value_ir.clone(),
            );
            ctx.stack.push_ir(
                crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(value)),
                value_ir,
            );
            return;
        }
        if crate::graph::unit_arena::must_rc(value).as_any().downcast_ref::<crate::flash::abc::avm2::model::new_activation_avm2_item::NewActivationAvm2Item>().is_some()
                || crate::graph::unit_arena::must_rc(value).as_any().downcast_ref::<crate::flash::abc::avm2::model::clauses::exception_avm2_item::ExceptionAvm2Item>().is_some()
            {
                ctx.stack.push_ir(crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(value)), value_ir.clone());
            } else if let Some(temp) = crate::graph::model::has_temp_index::temp_index_of(&**crate::graph::unit_arena::must_rc(value)) {
                // Alias-visible mutation (risk
                // 1): the refcount bump through the old
                // output list stays old-side until the
                // output flip; S4 makes it pass-local.
                for index in (0..ctx.output.len()).rev() {
                    let matched = {
                        let Some(arena) = crate::graph::item_arena::current_arena() else {
                            break;
                        };
                        let mut arena = arena.borrow_mut();
                        arena
                            .get_mut(ctx.output[index])
                            .as_any_mut()
                            .downcast_mut::<crate::graph::model::set_temporary_item::SetTemporaryItem>()
                            .is_some_and(|set_temp| {
                                let found = set_temp.temp_index == temp;
                                if found {
                                    set_temp.ref_count += 1;
                                }
                                found
                            })
                    };
                    if matched {
                        break;
                    }
                }
                ctx.stack.push_ir(crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(value)), value_ir.clone());
                ctx.stack.push_ir(
                    crate::graph::item_arena::alloc_current(Box::new(crate::graph::model::duplicate_item::DuplicateItem::new(
                        Some(crate::flash::abc::avm2::graph::avm2_graph_target_dialect::Avm2GraphTargetDialect::instance()),
                        Some(crate::graph::unit_arena::alloc_source_current(ins_rc.clone())),
                        line_start,
                        crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(value)),
                        temp,
                    ))),
                    temp_ir(temp, value_ir, false, true, dup_line)
                );
                return;
            } else {
                *ctx.max_temp_index += 1;
                temp_index = *ctx.max_temp_index;
                let temp = temp_index;
                ctx.stack.finish_block(ctx.output);
                ctx.stack.add_to_output(Box::new(crate::graph::model::set_temporary_item::SetTemporaryItem::new(
                    Some(crate::flash::abc::avm2::graph::avm2_graph_target_dialect::Avm2GraphTargetDialect::instance()),
                    Some(crate::graph::unit_arena::alloc_source_current(ins_rc.clone())),
                    line_start,
                    crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(value)),
                    temp,
                    "dup",
                    2,
                )));
                ctx.stack.finish_block(ctx.output);
                ctx.stack.push_ir(
                    crate::graph::item_arena::alloc_current(Box::new(crate::graph::model::duplicate_source_item::DuplicateSourceItem::new(
                        Some(crate::flash::abc::avm2::graph::avm2_graph_target_dialect::Avm2GraphTargetDialect::instance()),
                        Some(crate::graph::unit_arena::alloc_source_current(ins_rc.clone())),
                        line_start,
                        crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(value)),
                        temp,
                    ))),
                    crate::ir::Expr::at(
                        crate::ir::ExprKind::Temp {
                            index: temp,
                            value: Some(value_ir.clone()),
                            dup_src: true,
                            dup: false,
                            set: false,
                            declaration: false,
                        },
                        dup_line,
                    ),
                );
            }
        ctx.stack.push_ir(
            crate::graph::item_arena::alloc_current(Box::new(crate::graph::model::duplicate_item::DuplicateItem::new(
                Some(crate::flash::abc::avm2::graph::avm2_graph_target_dialect::Avm2GraphTargetDialect::instance()),
                Some(crate::graph::unit_arena::alloc_source_current(ins_rc)),
                line_start,
                crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(value)),
                temp_index,
            ))),
            temp_ir(temp_index, value_ir, false, true, dup_line)
        );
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
        _abc: Option<&ash_abc_core::structured::Abc>,
    ) -> i32 {
        1
    }

    fn stack_push_count(
        &self,
        _ins: &Avm2Instruction,
        _abc: Option<&ash_abc_core::structured::Abc>,
    ) -> i32 {
        2
    }
}
