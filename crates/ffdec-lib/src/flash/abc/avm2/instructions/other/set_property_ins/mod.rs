// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.SetPropertyIns`
//! (with `handleCompound`; the `handleSetProperty`
//! entry lives in `handle`, its TestIncDec segments
//! in `incdec_local`, and the prefix/postfix folds in
//! `folds` -- splits recorded for the line gate).
//! `InitPropertyIns` is in `init_property_ins`.

pub mod fold_helpers;
pub mod folds;
pub mod handle;
pub mod handle_dup;
pub mod incdec_air;
pub mod incdec_dup;
pub mod incdec_dup_probe;
pub mod incdec_local;
pub mod init_property_ins;
pub mod init_vector;

mod behavior;
pub use behavior::SetPropertyBehavior;

use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
use crate::flash::abc::avm2::model::find_property_avm2_item::FindPropertyAvm2Item;
use crate::flash::abc::avm2::model::full_multiname_avm2_item::FullMultinameAvm2Item;
use crate::flash::abc::avm2::model::get_lex_avm2_item::GetLexAvm2Item;
use crate::flash::abc::avm2::model::get_property_avm2_item::GetPropertyAvm2Item;
use crate::flash::abc::avm2::model::init_property_avm2_item::InitPropertyAvm2Item;
use crate::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
use crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
use crate::flash::abc::avm2::model::set_property_avm2_item::SetPropertyAvm2Item;
use crate::flash::abc::avm2::model::set_type_avm2_item::SetTypeAvm2Item;
use crate::graph::graph_target_item::{GraphTargetItem, objects_value_equals};
use crate::graph::model::compoundable_binary_op::{binary_op_sides, is_compoundable_binary_op};
use crate::graph::model::duplicate_item::DuplicateItem;
use crate::graph::model::duplicate_source_item::DuplicateSourceItem;
use crate::graph::model::set_temporary_item::SetTemporaryItem;

/// SetProperty instruction behavior (Java
/// `SetPropertyIns`, implements `SetTypeIns`).
pub struct SetPropertyIns;

impl InsBehavior for SetPropertyIns {
    fn definition(&self) -> InstructionDefinition {
        crate::flash::abc::avm2::instructions::instruction_set_at(
            crate::flash::abc::avm2::instructions::avm2_instructions::SetProperty,
        )
        .cloned()
        .unwrap_or_else(|| {
            InstructionDefinition::unknown(
                crate::flash::abc::avm2::instructions::avm2_instructions::SetProperty,
            )
        })
    }

    fn translate(&self, ctx: &mut InsTranslateCtx) {
        handle::handle_set_property(ctx, false);
    }

    fn stack_pop_count(
        &self,
        ins: &Avm2Instruction,
        abc: Option<&ash_abc_core::structured::Abc>,
    ) -> i32 {
        let multiname_index = ins.operands.first().copied().unwrap_or(0);
        2 + super::super::ins_behavior::executing_helpers::multiname_stack_extra(
            abc,
            multiname_index,
        )
    }
}

/// Java `SetPropertyIns.handleCompound`.
#[expect(
    clippy::too_many_lines,
    reason = "faithful port of the Java handleCompound two-block structure"
)]
#[expect(
    clippy::expect_used,
    reason = "unit arena installed by translate entry points"
)]
pub(super) fn handle_compound(
    ctx: &mut InsTranslateCtx,
    obj: crate::graph::item_arena::ItemId,
    multiname: &mut FullMultinameAvm2Item,
    value: crate::graph::item_arena::ItemId,
    result: &mut dyn SetTypeAvm2Item,
) {
    let obj_rc = crate::graph::unit_arena::must_rc(obj);
    let value_rc = crate::graph::unit_arena::must_rc(value);
    if let Some(value_local) = value_rc.as_any().downcast_ref::<LocalRegAvm2Item>()
        && let Some(name_local) = multiname.name.and_then(|__value_id| {
            crate::graph::item_arena::with_item(__value_id, |name| {
                name.as_any()
                    .downcast_ref::<LocalRegAvm2Item>()
                    .map(crate::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item::arena_copy)
            })
            .unwrap_or_default()
        })
        && ctx.output.len() > 2
    {
        let tail_value = {
            {
                {
                    ctx.output.last().and_then(|id| {
                        crate::graph::item_arena::current_arena().and_then(|arena| {
                            arena
                                .borrow()
                                .get(*id)
                                .as_any()
                                .downcast_ref::<SetLocalAvm2Item>()
                                .map(crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item::arena_copy)
                        })
                    })
                }
            }
        };
        let tail_name = {
            {
                {
                    ctx.output.get(ctx.output.len() - 2).and_then(|id| {
                        crate::graph::item_arena::current_arena().and_then(|arena| {
                            arena
                                .borrow()
                                .get(*id)
                                .as_any()
                                .downcast_ref::<SetLocalAvm2Item>()
                                .map(crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item::arena_copy)
                        })
                    })
                }
            }
        };
        if let (Some(set_loc_val), Some(set_loc_name)) = (tail_value, tail_name)
            && set_loc_val.reg_index == value_local.reg_index
            && set_loc_name.reg_index == name_local.reg_index
            && let Some(binary_value) = set_loc_val.base().value
            && is_compoundable_binary_op(&**crate::graph::unit_arena::must_rc(
                crate::graph::item_arena::with_item(binary_value, |item| {
                    item.get_not_coerced(binary_value)
                })
                .expect("unit arena installed"),
            ))
            && let Some((left, right, operator)) =
                binary_op_sides(&**crate::graph::unit_arena::must_rc(
                    crate::graph::item_arena::with_item(binary_value, |item| {
                        item.get_not_coerced(binary_value)
                    })
                    .expect("unit arena installed"),
                ))
        {
            let left_nc =
                crate::graph::item_arena::with_item(left, |item| item.get_not_coerced(left))
                    .expect("unit arena installed");
            if let Some(get_prop) = crate::graph::unit_arena::must_rc(left_nc)
                .as_any()
                .downcast_ref::<GetPropertyAvm2Item>()
                && crate::graph::unit_arena::must_rc(get_prop.property_name)
                    .as_any()
                    .downcast_ref::<FullMultinameAvm2Item>()
                    .is_some_and(|fm| fm.compare_same(multiname))
                && objects_value_equals(get_prop.object, obj)
            {
                multiname.name = set_loc_name.base().value;
                result.set_compound_value(Some(right));
                result.set_compound_operator(Some(operator));
                ctx.output.pop();
                ctx.output.pop();
            }
        }
    }

    let not_coerced =
        crate::graph::item_arena::with_item(value, |item| item.get_not_coerced(value))
            .expect("unit arena installed");
    if !is_compoundable_binary_op(&**crate::graph::unit_arena::must_rc(not_coerced))
        || obj_rc.has_side_effect()
        || multiname.has_side_effect()
    {
        return;
    }
    let Some((left, right, operator)) =
        binary_op_sides(&**crate::graph::unit_arena::must_rc(not_coerced))
    else {
        return;
    };
    let left_nc = crate::graph::item_arena::with_item(left, |item| item.get_not_coerced(left))
        .expect("unit arena installed");
    if let Some(get_lex) = crate::graph::unit_arena::must_rc(left_nc)
        .as_any()
        .downcast_ref::<GetLexAvm2Item>()
    {
        // Java: constants.getMultiname(idx).equals(
        // getLex.propertyName) -- ported as index
        // equality (documented proxy).
        if crate::graph::unit_arena::must_rc(
            crate::graph::item_arena::with_item(obj, |item| item.get_through_duplicate(obj))
                .expect("unit arena installed"),
        )
        .as_any()
        .downcast_ref::<FindPropertyAvm2Item>()
        .is_some()
            && get_lex.multiname_index == multiname.multiname_index
        {
            result.set_compound_value(Some(right));
            result.set_compound_operator(Some(operator));
        }
        return;
    }
    if let Some(prop_item) = crate::graph::unit_arena::must_rc(left_nc)
        .as_any()
        .downcast_ref::<GetPropertyAvm2Item>()
        && objects_value_equals(
            crate::graph::item_arena::with_item(obj, |item| item.get_through_duplicate(obj))
                .expect("unit arena installed"),
            crate::graph::item_arena::with_item(prop_item.object, |item| {
                item.get_through_duplicate(prop_item.object)
            })
            .unwrap_or(prop_item.object),
        )
        && objects_value_equals(
            crate::graph::item_arena::alloc_current(Box::new(multiname.arena_copy())),
            prop_item.property_name,
        )
    {
        result.set_compound_value(Some(right));
        result.set_compound_operator(Some(operator));

        if let Some(dup) = crate::graph::unit_arena::must_rc(prop_item.object)
            .as_any()
            .downcast_ref::<DuplicateItem>()
            .map(crate::graph::model::duplicate_item::DuplicateItem::arena_copy)
            && {
                {
                    {
                        ctx.output.last().is_some_and(|id| {
                            crate::graph::item_arena::current_arena().is_some_and(|arena| {
                                arena
                                    .borrow()
                                    .get(*id)
                                    .as_any()
                                    .downcast_ref::<SetTemporaryItem>()
                                    .is_some_and(|st| st.temp_index == dup.temp_index)
                            })
                        })
                    }
                }
            }
        {
            ctx.output.pop();
            ctx.stack.move_to_stack(ctx.output);
        }

        if let Some(set_prop) = result.as_any_mut().downcast_mut::<SetPropertyAvm2Item>()
            && crate::graph::unit_arena::must_rc(set_prop.object)
                .as_any()
                .downcast_ref::<DuplicateSourceItem>()
                .is_some()
            && let Some(object_value) =
                crate::graph::item_arena::with_item(set_prop.object, |item| item.base().value)
                    .unwrap_or_default()
                    .map(crate::graph::item_arena::clone_id)
        {
            set_prop.object = crate::graph::item_arena::alloc_current(object_value);
        }
        if let Some(init_prop) = result.as_any_mut().downcast_mut::<InitPropertyAvm2Item>()
            && crate::graph::unit_arena::must_rc(init_prop.object)
                .as_any()
                .downcast_ref::<DuplicateSourceItem>()
                .is_some()
            && let Some(object_value) =
                crate::graph::item_arena::with_item(init_prop.object, |item| item.base().value)
                    .unwrap_or_default()
                    .map(crate::graph::item_arena::clone_id)
        {
            init_prop.object = crate::graph::item_arena::alloc_current(object_value);
        }
    }
}

// Avm2ConstantPool / LocalDataArea are referenced by
// the trait signatures in scope for readers; keep the
// imports used via the definition helper types.
