// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped InsBehavior bodies (construct_ins) — .
//! Each inline module is the former per-class file; enum dispatch in `behavior`.

pub mod construct_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.construction.ConstructIns`.

    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::model::construct_avm2_item::ConstructAvm2Item;
    use crate::flash::abc::avm2::model::escape_x_attr_avm2_item::EscapeXAttrAvm2Item;
    use crate::flash::abc::avm2::model::escape_x_elem_avm2_item::EscapeXElemAvm2Item;
    use crate::flash::abc::avm2::model::find_property_avm2_item::FindPropertyAvm2Item;
    use crate::flash::abc::avm2::model::full_multiname_avm2_item::FullMultinameAvm2Item;
    use crate::flash::abc::avm2::model::get_lex_avm2_item::GetLexAvm2Item;
    use crate::flash::abc::avm2::model::get_property_avm2_item::GetPropertyAvm2Item;
    use crate::flash::abc::avm2::model::operations::add_avm2_item::AddAvm2Item;
    use crate::flash::abc::avm2::model::reg_exp_avm2_item::RegExpAvm2Item;
    use crate::flash::abc::avm2::model::string_avm2_item::StringAvm2Item;
    use crate::flash::abc::avm2::model::xml_avm2_item::XmlAvm2Item;
    use crate::graph::graph_target_item::GraphTargetItem;

    /// Construct instruction behavior (Java `ConstructIns`).
    pub struct ConstructIns;

    impl InsBehavior for ConstructIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::Construct,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::Construct,
                )
            })
        }

        fn is_not_compile_time_supported(&self) -> bool {
            true
        }

        #[expect(
            clippy::too_many_lines,
            reason = "faithful port of the Java ConstructIns.translate XML/RegExp/construct dispatch"
        )]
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

            let mut is_xml = false;
            if let Some(gpt) = crate::graph::unit_arena::must_rc(obj)
                .as_any()
                .downcast_ref::<GetPropertyAvm2Item>()
                && let Some(fpt) = crate::graph::unit_arena::must_rc(gpt.object)
                    .as_any()
                    .downcast_ref::<FindPropertyAvm2Item>()
                && let Some(abc) = ctx.local_data.abc.as_ref()
                && let Some(fpt_mult) = crate::graph::unit_arena::must_rc(fpt.property_name)
                    .as_any()
                    .downcast_ref::<FullMultinameAvm2Item>()
                && let Some(gpt_mult) = crate::graph::unit_arena::must_rc(gpt.property_name)
                    .as_any()
                    .downcast_ref::<FullMultinameAvm2Item>()
            {
                // Java casts both property names to
                // FullMultinameAVM2Item; a non-multiname name
                // ports as not-XML instead of throwing.
                is_xml = fpt_mult.is_xml(
                    abc,
                    &ctx.local_data.local_reg_names,
                    &ctx.local_data.fully_qualified_names,
                    &ctx.local_data.seen_methods,
                ) && gpt_mult.is_xml(
                    abc,
                    &ctx.local_data.local_reg_names,
                    &ctx.local_data.fully_qualified_names,
                    &ctx.local_data.seen_methods,
                );
            }
            if let Some(glt) = crate::graph::unit_arena::must_rc(obj)
                .as_any()
                .downcast_ref::<GetLexAvm2Item>()
                && let Some(constants) = &ctx.local_data.constants_avm2
            {
                is_xml = constants.multiname_get_name(
                    glt.multiname_index,
                    &ctx.local_data.used_deobfuscations,
                    &ctx.local_data.fully_qualified_names,
                    true,
                    true,
                ) == "XML";
            }

            if is_xml && args.len() == 1 {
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

            let mut is_reg_exp = false;
            if let Some(gpt) = crate::graph::unit_arena::must_rc(obj)
                .as_any()
                .downcast_ref::<GetPropertyAvm2Item>()
                && let Some(fpt) = crate::graph::unit_arena::must_rc(gpt.object)
                    .as_any()
                    .downcast_ref::<FindPropertyAvm2Item>()
                && let Some(abc) = ctx.local_data.abc.as_ref()
                && let Some(fpt_mult) = crate::graph::unit_arena::must_rc(fpt.property_name)
                    .as_any()
                    .downcast_ref::<FullMultinameAvm2Item>()
                && let Some(gpt_mult) = crate::graph::unit_arena::must_rc(gpt.property_name)
                    .as_any()
                    .downcast_ref::<FullMultinameAvm2Item>()
            {
                is_reg_exp = fpt_mult.is_top_level(
                    "RegExp",
                    abc,
                    &ctx.local_data.local_reg_names,
                    &ctx.local_data.fully_qualified_names,
                    &ctx.local_data.seen_methods,
                ) && gpt_mult.is_top_level(
                    "RegExp",
                    abc,
                    &ctx.local_data.local_reg_names,
                    &ctx.local_data.fully_qualified_names,
                    &ctx.local_data.seen_methods,
                );
            }
            if let Some(glt) = crate::graph::unit_arena::must_rc(obj)
                .as_any()
                .downcast_ref::<GetLexAvm2Item>()
                && let Some(constants) = &ctx.local_data.constants_avm2
            {
                is_reg_exp = constants.multiname_get_name(
                    glt.multiname_index,
                    &ctx.local_data.used_deobfuscations,
                    &ctx.local_data.fully_qualified_names,
                    true,
                    true,
                ) == "RegExp";
            }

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

            ctx.stack.push_auto(
                crate::graph::item_arena::alloc_current(Box::new(ConstructAvm2Item::new(
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
                    crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(
                        obj,
                    )),
                    args,
                ))),
                ctx.local_data,
                crate::ir::Dialect::As3,
            );
        }

        fn execute(
            &self,
            lda: &mut LocalDataArea,
            constants: &Avm2ConstantPool,
            ins: &Avm2Instruction,
        ) -> Result<bool, Avm2ExecutionException> {
            // Java pops the arguments into a fresh list via
            // `passArguments.set(i, pop())`, which throws
            // IndexOutOfBoundsException on the first iteration
            // when argCount > 0 (the list is empty), and pushes
            // an `ObjectType` -- outside the port's primitive
            // ECMA domain. The pops are preserved; execution
            // reports not-executed (deferred object domain).
            let arg_count = ins.get_param_as_long(constants, 0);
            for _ in 0..arg_count.max(0) {
                lda.operand_stack.pop();
            }
            lda.operand_stack.pop();
            Ok(false)
        }

        fn stack_pop_count(
            &self,
            ins: &Avm2Instruction,
            _abc: Option<&ash_abc_core::structured::Abc>,
        ) -> i32 {
            ins.operands.first().copied().unwrap_or(0) + 1
        }

        fn stack_push_count(
            &self,
            _ins: &Avm2Instruction,
            _abc: Option<&ash_abc_core::structured::Abc>,
        ) -> i32 {
            1
        }
    }

    /// Java `ConstructIns.walkXML`.
    pub fn walk_xml(
        item: &dyn GraphTargetItem,
        list: &mut Vec<crate::graph::item_arena::ItemId>,
    ) -> bool {
        let ret = walk_xml_sub(item, list);
        ret || (list.len() == 1
            && crate::graph::item_arena::with_item(list[0], |i| {
                i.as_any().downcast_ref::<StringAvm2Item>().is_some()
            })
            .unwrap_or_default())
    }

    /// Java `ConstructIns.walkXMLSub`.
    pub fn walk_xml_sub(
        item: &dyn GraphTargetItem,
        list: &mut Vec<crate::graph::item_arena::ItemId>,
    ) -> bool {
        if let Some(add) = item.as_any().downcast_ref::<AddAvm2Item>() {
            let base = add.binary_base();
            let left_ret = crate::graph::item_arena::item_rc(base.left_side)
                .as_deref()
                .is_some_and(|rc| walk_xml_sub(&**rc, list));
            let right_ret = crate::graph::item_arena::item_rc(base.right_side)
                .as_deref()
                .is_some_and(|rc| walk_xml_sub(&**rc, list));
            return left_ret || right_ret;
        }
        if item
            .as_any()
            .downcast_ref::<EscapeXElemAvm2Item>()
            .is_some()
            || item
                .as_any()
                .downcast_ref::<EscapeXAttrAvm2Item>()
                .is_some()
        {
            list.push(crate::graph::item_arena::alloc_current(item.clone_box()));
            return true;
        }
        list.push(crate::graph::item_arena::alloc_current(item.clone_box()));
        false
    }
}
