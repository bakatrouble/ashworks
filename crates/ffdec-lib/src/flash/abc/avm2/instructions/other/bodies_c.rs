// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped InsBehavior bodies (get_property_ins) — .
//! Each inline module is the former per-class file; enum dispatch in `behavior`.

pub mod get_property_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.GetPropertyIns.java`.
    use std::rc::Rc;

    use crate::flash::EcmaValue;
    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::instructions::ins_behavior::executing_helpers::{
        multiname_stack_extra, multiname_str, scan_slot_const_type,
    };
    use crate::flash::abc::avm2::instructions::ins_behavior::pop_operand;
    use crate::flash::abc::avm2::instructions::ins_behavior::resolve_multiname_translate;

    use crate::flash::abc::avm2::model::avm2_item::Avm2Item;
    use crate::flash::abc::avm2::model::find_property_avm2_item::FindPropertyAvm2Item;
    use crate::flash::abc::avm2::model::full_multiname_avm2_item::FullMultinameAvm2Item;
    use crate::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;

    use crate::flash::abc::avm2::model::get_property_avm2_item::GetPropertyAvm2Item;
    use crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
    use crate::graph::graph_source_item::GraphSourceItem;
    use crate::graph::graph_target_item::{GraphTargetItem, objects_value_equals};
    use crate::graph::model::duplicate_item::DuplicateItem;
    use crate::graph::model::duplicate_source_item::DuplicateSourceItem;
    use crate::graph::model::set_temporary_item::SetTemporaryItem;
    use crate::graph::type_item::TypeItem;

    /// Resolved property type triple (Java `Reference`
    /// out-params of `resolvePropertyType`).
    pub struct PropertyTypeResolution {
        /// Declared type (Java `type`).
        pub type_item: Box<dyn GraphTargetItem>,
        /// Call type (Java `callType`).
        pub call_type: Box<dyn GraphTargetItem>,
        /// Static flag (Java `isStatic`).
        pub is_static: bool,
    }

    /// Java `GetPropertyIns.resolvePropertyType`. The
    /// AbcIndexing branches are skipped while the port has
    /// no `abcIndex` (Java guards them with
    /// `abcIndex != null`); the trait scan and UNKNOWN
    /// defaults are faithful.
    #[must_use]
    pub fn resolve_property_type(
        ctx: &InsTranslateCtx,
        obj: &dyn GraphTargetItem,
        multiname: &FullMultinameAvm2Item,
    ) -> PropertyTypeResolution {
        let mut resolution = PropertyTypeResolution {
            type_item: Box::new(TypeItem::unknown()),
            call_type: Box::new(TypeItem::unknown()),
            is_static: false,
        };
        let Some(find_prop) = obj.as_any().downcast_ref::<FindPropertyAvm2Item>() else {
            return resolution;
        };
        if !objects_value_equals(
            &**crate::graph::unit_arena::must_rc(find_prop.property_name),
            multiname,
        ) {
            return resolution;
        }
        let multiname_string = multiname_str(ctx, multiname.multiname_index);
        if let Some(ty) = scan_slot_const_type(ctx, &multiname_string) {
            resolution.type_item = ty.clone_box();
            resolution.call_type = ty;
        }
        resolution
    }

    /// GetProperty instruction behavior (Java
    /// `GetPropertyIns`).
    pub struct GetPropertyIns;

    impl InsBehavior for GetPropertyIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::GetProperty,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::GetProperty,
                )
            })
        }

        fn execute(
            &self,
            lda: &mut LocalDataArea,
            constants: &Avm2ConstantPool,
            ins: &Avm2Instruction,
        ) -> Result<bool, Avm2ExecutionException> {
            // Java handles only MULTINAMEL against the
            // empty array/object sentinels (6e-112: identity
            // branches landed with the ecma Object/Array
            // extension); other multinames report
            // not-executed. The Java fallthrough returns
            // true having popped both operands and pushed
            // nothing (preserved as written).
            use ash_abc_core::constant_pool::Multiname;

            use crate::flash::ecma::array_type::ArrayType;
            use crate::flash::ecma::object_type::ObjectType;

            let multiname_index = ins.operands.first().copied().unwrap_or(0);
            if matches!(
                constants.get_multiname(multiname_index),
                Some(Multiname::MultinameL { .. })
            ) {
                let name = pop_operand(lda).to_string_value();
                let obj = pop_operand(lda);
                match &obj {
                    EcmaValue::Array(array) if Rc::ptr_eq(array, &ArrayType::empty_array()) => {
                        if name == "length" {
                            lda.operand_stack.push(EcmaValue::Number(0.0));
                        } else {
                            lda.operand_stack.push(EcmaValue::Undefined);
                        }
                    }
                    EcmaValue::Object(object)
                        if Rc::ptr_eq(object, &ObjectType::empty_object()) =>
                    {
                        lda.operand_stack.push(EcmaValue::Undefined);
                    }
                    _ => {}
                }
                return Ok(true);
            }
            Ok(false)
        }

        #[expect(
            clippy::too_many_lines,
            reason = "faithful port of the Java dup-removal rewrite chain in GetPropertyIns.translate"
        )]
        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let multiname_index = ctx.operand(0);
            let mut multiname = resolve_multiname_translate(ctx, true, multiname_index);
            let (obj, _obj_ir) = ctx.pop_entry_required();

            // Dup removals (Java `==` identity ports as
            // structural equality; documented clone
            // deviation as elsewhere).
            let remove_dup_rewrites =
                |fm_name: &mut Option<crate::graph::item_arena::ItemId>,
                 multi_name: &mut Option<crate::graph::item_arena::ItemId>,
                 is_namespace: bool,
                 ctx: &mut InsTranslateCtx| {
                    let _ = is_namespace;
                    let Some(name_id) = *fm_name else {
                        return;
                    };
                    let is_dup = crate::graph::item_arena::with_item(name_id, |item| {
                        item.as_any().downcast_ref::<DuplicateItem>().is_some()
                            || item
                                .as_any()
                                .downcast_ref::<DuplicateSourceItem>()
                                .is_some()
                    })
                    .unwrap_or_default();
                    if !is_dup {
                        return;
                    }
                    let Some(multi_id) = *multi_name else {
                        return;
                    };
                    let through_fm = crate::graph::item_arena::with_item(name_id, |item| {
                        item.get_through_duplicate(name_id)
                    })
                    .unwrap_or(name_id);
                    let through_multi = crate::graph::item_arena::with_item(multi_id, |item| {
                        item.get_through_duplicate(multi_id)
                    })
                    .unwrap_or(multi_id);
                    if !objects_value_equals(
                        &**crate::graph::unit_arena::must_rc(through_fm),
                        &**crate::graph::unit_arena::must_rc(through_multi),
                    ) {
                        return;
                    }
                    let temp_index = crate::graph::item_arena::with_item(name_id, |item| {
                        item.as_any()
                            .downcast_ref::<DuplicateItem>()
                            .map(|dup| dup.temp_index)
                            .or_else(|| {
                                item.as_any()
                                    .downcast_ref::<DuplicateSourceItem>()
                                    .map(|dup| dup.temp_index)
                            })
                    })
                    .unwrap_or_default();
                    *fm_name =
                        crate::graph::item_arena::with_item(name_id, |item| item.base().value)
                            .unwrap_or_default();
                    *multi_name = Some(crate::graph::item_arena::alloc_current(
                        crate::graph::item_arena::clone_id(through_multi),
                    ));
                    let tail_temp = {
                        {
                            {
                                ctx.output.last().and_then(|id| {
                                    crate::graph::item_arena::current_arena().and_then(|arena| {
                                        arena
                                            .borrow()
                                            .get(*id)
                                            .as_any()
                                            .downcast_ref::<SetTemporaryItem>()
                                            .map(|st| st.temp_index)
                                    })
                                })
                            }
                        }
                    };
                    if let Some(temp_index) = temp_index
                        && tail_temp == Some(temp_index)
                    {
                        ctx.output.pop();
                    }
                };

            if let Some(property_id) = crate::graph::item_arena::with_item(obj, |item| {
                item.as_any()
                    .downcast_ref::<FindPropertyAvm2Item>()
                    .map(|fp| fp.property_name)
            })
            .flatten()
            {
                crate::graph::item_arena::with_item_mut(property_id, |item| {
                    if let Some(fm) = item.as_any_mut().downcast_mut::<FullMultinameAvm2Item>() {
                        // LocalReg name dedup against a SetLocal
                        // output tail with exactly two usages.
                        let dedup_local = {
                            let name_is_local = fm.name.and_then(|name_id| {
                                crate::graph::item_arena::with_item(name_id, |name| {
                                    name.as_any()
                                        .downcast_ref::<LocalRegAvm2Item>()
                                        .map(|item| item.reg_index)
                                })
                                .unwrap_or_default()
                            });
                            let multi_is_local = multiname.name.and_then(|name_id| {
                                crate::graph::item_arena::with_item(name_id, |name| {
                                    name.as_any()
                                        .downcast_ref::<LocalRegAvm2Item>()
                                        .map(|item| item.reg_index)
                                })
                                .unwrap_or_default()
                            });
                            match (name_is_local, multi_is_local) {
                                (Some(reg1), Some(reg2)) => {
                                    let tail = {
                                        {
                                            {
                                                ctx.output.last().and_then(|id| {
                                                    crate::graph::item_arena::current_arena()
                                                        .and_then(|arena| {
                                                            let arena = arena.borrow();
                                                            arena
                                                                .get(*id)
                                                                .as_any()
                                                                .downcast_ref::<SetLocalAvm2Item>()
                                                                .filter(|set_local| {
                                                                    set_local.reg_index == reg1
                                                                        && set_local.reg_index
                                                                            == reg2
                                                                })
                                                                .map(|set_local| {
                                                                    (
                                                    set_local
                                                        .base()
                                                        .value
                                                        .map(crate::graph::item_arena::clone_id),
                                                    set_local.typed_instruction(),
                                                )
                                                                })
                                                        })
                                                })
                                            }
                                        }
                                    };
                                    tail.and_then(|(value, src)| src.map(|src| (value, src)))
                                }
                                _ => None,
                            }
                        };
                        if let Some((value, src)) = dedup_local
                        && let Some(code) = ctx.code.clone()
                        && let Ok(ip) = code.adr2pos(src.get_address())
                        && crate::flash::abc::avm2::instructions::localregs::get_local_type_ins::fold_unsigned::usages_of(ctx, ip)
                            .len()
                            == 2
                    {
                        fm.name = value.map(crate::graph::item_arena::alloc_current);
                        ctx.output.pop();
                    }

                        remove_dup_rewrites(&mut fm.name, &mut multiname.name, false, ctx);

                        // Namespace SetLocal dedup (single usage).
                        let ns_dedup = {
                            let multi_ns_local = multiname.namespace.and_then(|__value_id| {
                                crate::graph::item_arena::with_item(__value_id, |ns| {
                                    ns.as_any()
                                        .downcast_ref::<LocalRegAvm2Item>()
                                        .map(|item| item.reg_index)
                                })
                                .unwrap_or_default()
                            });
                            fm.namespace
                                .and_then(|__value_id| {
                                    crate::graph::item_arena::with_item(__value_id, |ns| {
                                        ns.as_any().downcast_ref::<SetLocalAvm2Item>().cloned()
                                    })
                                    .unwrap_or_default()
                                })
                                .filter(|set_local| Some(set_local.reg_index) == multi_ns_local)
                                .map(|set_local| {
                                    (
                                        set_local
                                            .base()
                                            .value
                                            .map(crate::graph::item_arena::clone_id),
                                        set_local.typed_instruction(),
                                    )
                                })
                                .and_then(|(value, src)| src.map(|src| (value, src)))
                        };
                        if let Some((value, src)) = ns_dedup
                        && let Some(code) = ctx.code.clone()
                        && let Ok(ip) = code.adr2pos(src.get_address())
                        && crate::flash::abc::avm2::instructions::localregs::get_local_type_ins::fold_unsigned::usages_of(ctx, ip)
                            .len()
                            == 1
                    {
                        fm.namespace = value.map(crate::graph::item_arena::alloc_current);
                    }

                        remove_dup_rewrites(&mut fm.namespace, &mut multiname.namespace, true, ctx);
                        ctx.stack.move_to_stack(ctx.output);
                    }
                });
            }

            let resolution =
                resolve_property_type(ctx, &**crate::graph::unit_arena::must_rc(obj), &multiname);
            ctx.stack.push_auto(
                crate::graph::item_arena::alloc_current(Box::new(GetPropertyAvm2Item::new(
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
                    crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(
                        obj,
                    )),
                    crate::graph::item_arena::alloc_current(Box::new(multiname)),
                    Some(crate::graph::item_arena::alloc_current(
                        resolution.type_item,
                    )),
                    Some(crate::graph::item_arena::alloc_current(
                        resolution.call_type,
                    )),
                    resolution.is_static,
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
