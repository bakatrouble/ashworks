// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped InsBehavior bodies (new_object_ins) — .
//! Each inline module is the former per-class file; enum dispatch in `behavior`.

#![expect(
    clippy::expect_used,
    reason = "unit arena installed by translate entry points"
)]

pub mod new_object_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.construction.NewObjectIns`.

    use crate::flash::EcmaValue;
    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;
    use crate::flash::ecma::object_type::ObjectType;

    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::model::name_value_pair::NameValuePair;
    use crate::flash::abc::avm2::model::new_object_avm2_item::NewObjectAvm2Item;
    use crate::flash::abc::avm2::model::null_avm2_item::NullAvm2Item;
    use crate::graph::graph_target_item::GraphTargetItem;
    use crate::graph::model::pop_item::PopItem;

    /// NewObject instruction behavior (Java `NewObjectIns`).
    pub struct NewObjectIns;

    impl InsBehavior for NewObjectIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::NewObject,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::NewObject,
                )
            })
        }

        fn execute(
            &self,
            lda: &mut LocalDataArea,
            _constants: &Avm2ConstantPool,
            ins: &Avm2Instruction,
        ) -> Result<bool, Avm2ExecutionException> {
            // Java NewObjectIns.execute: 0 args pushes
            // EMPTY_OBJECT (6e-112); other counts report
            // not-executed upstream (`//TODO: moar`).
            if ins.operands.first().copied().unwrap_or(0) == 0 {
                lda.operand_stack
                    .push(EcmaValue::Object(ObjectType::empty_object()));
                return Ok(true);
            }
            Ok(false)
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let arg_count = ctx.checked_arg_count(ctx.operand(0));
            let mut args: Vec<crate::graph::item_arena::ItemId> = Vec::new();
            let mut pairs_ir: Vec<crate::ir::ObjectPair> = Vec::new();
            for _ in 0..arg_count.max(0) {
                // No PopItems in this loop (upstream comment).
                let (value, value_ir) = ctx.pop_entry_required();
                if crate::graph::unit_arena::must_rc(value)
                    .as_any()
                    .downcast_ref::<PopItem>()
                    .is_some()
                {
                    let ins_rc = ctx.ins_rc();
                    let line = ctx.line_start_instruction.clone();
                    ctx.stack.push_auto(
                        crate::graph::item_arena::alloc_current(Box::new(NullAvm2Item::new(
                            Some(ins_rc),
                            line,
                        ))),
                        ctx.local_data,
                        crate::ir::Dialect::As3,
                    );
                    return;
                }
                let (name, name_ir) = ctx.pop_entry_required();
                if crate::graph::unit_arena::must_rc(value)
                    .as_any()
                    .downcast_ref::<PopItem>()
                    .is_some()
                {
                    // Upstream re-checks `value` (not `name`)
                    // here -- preserved as written (dead).
                    let ins_rc = ctx.ins_rc();
                    let line = ctx.line_start_instruction.clone();
                    ctx.stack.push_auto(
                        crate::graph::item_arena::alloc_current(Box::new(NullAvm2Item::new(
                            Some(ins_rc),
                            line,
                        ))),
                        ctx.local_data,
                        crate::ir::Dialect::As3,
                    );
                    return;
                }
                // NameValuePair paren rule (name_value_pair.rs):
                // parens unless the not-coerced name is a
                // string/number literal item.
                let not_coerced = crate::graph::item_arena::with_item(name, |item| {
                    item.get_not_coerced(crate::graph::item_arena::alloc_current(
                        crate::graph::item_arena::clone_id(name),
                    ))
                })
                .expect("unit arena installed");
                let nc_rc = crate::graph::unit_arena::must_rc(not_coerced);
                let nc_any = nc_rc.as_any();
                let name_paren = nc_any
                    .downcast_ref::<crate::flash::abc::avm2::model::string_avm2_item::StringAvm2Item>()
                    .is_none()
                    && nc_any
                        .downcast_ref::<crate::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item>()
                        .is_none()
                    && nc_any
                        .downcast_ref::<crate::flash::abc::avm2::model::double_value_avm2_item::DoubleValueAvm2Item>()
                        .is_none();
                // Convert-String names unwrap (name_value_pair.rs).
                let name_ir = match &name_ir.kind {
                    crate::ir::ExprKind::Convert { value: inner, ty }
                        if ty.is_type_item
                            && crate::ir::query::canonical_type_key("String")
                                .is_some_and(|k| ty.key.as_ref() == Some(&k)) =>
                    {
                        inner.clone()
                    }
                    _ => name_ir,
                };
                args.insert(
                    0,
                    crate::graph::item_arena::alloc_current(Box::new(NameValuePair::new(
                        crate::graph::item_arena::alloc_current(
                            crate::graph::item_arena::clone_id(name),
                        ),
                        Some(crate::graph::item_arena::alloc_current(
                            crate::graph::item_arena::clone_id(value),
                        )),
                    ))),
                );
                pairs_ir.insert(
                    0,
                    crate::ir::ObjectPair {
                        name: name_ir,
                        name_paren,
                        value: value_ir,
                    },
                );
            }
            let old_item = NewObjectAvm2Item::new(
                Some(ctx.ins_rc()),
                ctx.line_start_instruction.clone(),
                args,
            );
            let line = old_item.get_line();
            ctx.stack.push_ir(
                crate::graph::item_arena::alloc_current(Box::new(old_item)),
                crate::ir::Expr::at(crate::ir::ExprKind::ObjectLit(pairs_ir), line),
            );
        }

        fn stack_pop_count(
            &self,
            ins: &Avm2Instruction,
            _abc: Option<&ash_abc_core::structured::Abc>,
        ) -> i32 {
            ins.operands.first().copied().unwrap_or(0) * 2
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
