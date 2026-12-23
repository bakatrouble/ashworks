// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.SetPropertyIns`
//! (with `handleCompound`; the `handleSetProperty`
//! entry lives in `handle`, its TestIncDec segments
//! in `incdec_local`, and the prefix/postfix folds in
//! `folds` -- splits recorded for the line gate).
//! `InitPropertyIns` is in `init_property_ins`.

pub mod fold_checks;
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

use ash_ast::as2::ast::BinaryOperator;

use crate::graph::graph_target_item::GraphTargetItem;

use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::avm2_instructions::SetProperty;
use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
use crate::flash::abc::avm2::instructions::instruction_set_at;
use crate::flash::abc::avm2::model::find_property_avm2_item::FindPropertyAvm2Item;
use crate::flash::abc::avm2::model::full_multiname_avm2_item::FullMultinameAvm2Item;
use crate::flash::abc::avm2::model::get_lex_avm2_item::GetLexAvm2Item;
use crate::flash::abc::avm2::model::get_property_avm2_item::GetPropertyAvm2Item;
use crate::flash::abc::avm2::model::init_property_avm2_item::InitPropertyAvm2Item;
use crate::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
use crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
use crate::flash::abc::avm2::model::set_property_avm2_item::SetPropertyAvm2Item;
use crate::graph::graph_target_item::objects_value_equals;
use crate::graph::item_arena::alloc_current;
use crate::graph::item_arena::clone_id;
use crate::graph::item_arena::current_arena;
use crate::graph::item_arena::must_with_item;
use crate::graph::item_arena::with_item;
use crate::graph::item_arena::{ItemId, ItemRc};
use crate::graph::item_enum::GraphItem;
use crate::graph::model::compoundable_binary_op::{binary_op_sides, is_compoundable_binary_op};
use crate::graph::model::duplicate_item::DuplicateItem;
use crate::graph::model::duplicate_source_item::DuplicateSourceItem;
use crate::graph::model::set_temporary_item::SetTemporaryItem;
use crate::graph::unit_arena::must_rc;

/// SetProperty instruction behavior (Java
/// `SetPropertyIns`, implements `SetTypeIns`).
pub struct SetPropertyIns;

impl InsBehavior for SetPropertyIns {
    fn definition(&self) -> InstructionDefinition {
        instruction_set_at(SetProperty)
            .cloned()
            .unwrap_or_else(|| InstructionDefinition::unknown(SetProperty))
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
        2 + super::super::ins_behavior::executing_name_resolution::multiname_stack_extra(
            abc,
            multiname_index,
        )
    }
}

/// `set_compound_value` dispatch over the set-type variants
/// (Java `SetTypeAVM2Item.setCompoundValue`).
fn result_set_compound_value(result: &mut GraphItem, value: Option<ItemId>) {
    match result {
        GraphItem::InitPropertyAvm2Item(b) => b.set_compound_value(value),
        GraphItem::SetLocalAvm2Item(b) => b.set_compound_value(value),
        GraphItem::SetPropertyAvm2Item(b) => b.set_compound_value(value),
        GraphItem::SetSlotAvm2Item(b) => b.set_compound_value(value),
        GraphItem::SetSuperAvm2Item(b) => b.set_compound_value(value),
        _ => panic!("Not supported."),
    }
}

/// `set_compound_operator` dispatch over the set-type variants
/// (Java `SetTypeAVM2Item.setCompoundOperator`).
fn result_set_compound_operator(result: &mut GraphItem, operator: Option<BinaryOperator>) {
    match result {
        GraphItem::InitPropertyAvm2Item(b) => b.set_compound_operator(operator),
        GraphItem::SetLocalAvm2Item(b) => b.set_compound_operator(operator),
        GraphItem::SetPropertyAvm2Item(b) => b.set_compound_operator(operator),
        GraphItem::SetSlotAvm2Item(b) => b.set_compound_operator(operator),
        GraphItem::SetSuperAvm2Item(b) => b.set_compound_operator(operator),
        _ => panic!("Not supported."),
    }
}

/// Java `SetPropertyIns.handleCompound`.
pub(super) fn handle_compound(
    ctx: &mut InsTranslateCtx,
    obj: ItemId,
    multiname: &mut FullMultinameAvm2Item,
    value: ItemId,
    result: &mut GraphItem,
) {
    let obj_rc = must_rc(obj);
    let value_rc = must_rc(value);
    handle_local_tail_compound(ctx, obj, multiname, &value_rc, result);
    let not_coerced = must_with_item(value, |item| item.get_not_coerced(value));
    if !is_compoundable_binary_op(not_coerced) || obj_rc.has_side_effect() {
        return;
    }
    let Some((left, right, operator)) = binary_op_sides(not_coerced) else {
        return;
    };
    let left_nc = must_with_item(left, |item| item.get_not_coerced(left));
    if try_getlex_compound(obj, multiname, result, left_nc, right, operator) {
        return;
    }
    handle_getprop_compound(ctx, obj, multiname, result, left_nc, right, operator);
}

/// Local-register tail compound handling.
fn handle_local_tail_compound(
    ctx: &mut InsTranslateCtx,
    obj: ItemId,
    multiname: &mut FullMultinameAvm2Item,
    value_rc: &ItemRc,
    result: &mut GraphItem,
) {
    if let Some(value_local) = value_rc.as_item::<LocalRegAvm2Item>()
        && let Some(name_local) = multiname.name.and_then(|__value_id| {
            with_item(__value_id, |name| {
                name.as_item::<LocalRegAvm2Item>()
                    .map(LocalRegAvm2Item::arena_copy)
            })
            .unwrap_or_default()
        })
        && ctx.output.len() > 2
    {
        let tail_value = {
            {
                {
                    ctx.output.last().and_then(|id| {
                        current_arena().and_then(|arena| {
                            arena
                                .borrow()
                                .get(*id)
                                .as_item::<SetLocalAvm2Item>()
                                .map(SetLocalAvm2Item::arena_copy)
                        })
                    })
                }
            }
        };
        let tail_name = {
            {
                {
                    ctx.output.get(ctx.output.len() - 2).and_then(|id| {
                        current_arena().and_then(|arena| {
                            arena
                                .borrow()
                                .get(*id)
                                .as_item::<SetLocalAvm2Item>()
                                .map(SetLocalAvm2Item::arena_copy)
                        })
                    })
                }
            }
        };
        if let (Some(set_loc_val), Some(set_loc_name)) = (tail_value, tail_name)
            && set_loc_val.reg_index == value_local.reg_index
            && set_loc_name.reg_index == name_local.reg_index
            && let Some(binary_value) = set_loc_val.base().value
            && is_compoundable_binary_op(must_with_item(binary_value, |item| {
                item.get_not_coerced(binary_value)
            }))
            && let Some((left, right, operator)) =
                binary_op_sides(must_with_item(binary_value, |item| {
                    item.get_not_coerced(binary_value)
                }))
        {
            let left_nc = must_with_item(left, |item| item.get_not_coerced(left));
            if let Some(get_prop) = must_rc(left_nc).as_item::<GetPropertyAvm2Item>()
                && must_rc(get_prop.property_name)
                    .as_item::<FullMultinameAvm2Item>()
                    .is_some_and(|fm| fm.compare_same(multiname))
                && objects_value_equals(get_prop.object, obj)
            {
                multiname.name = set_loc_name.base().value;
                result_set_compound_value(result, Some(right));
                result_set_compound_operator(result, Some(operator));
                ctx.output.pop();
                ctx.output.pop();
            }
        }
    }
}

/// GetLex compound handling; `true` when handled.
fn try_getlex_compound(
    obj: ItemId,
    multiname: &FullMultinameAvm2Item,
    result: &mut GraphItem,
    left_nc: ItemId,
    right: ItemId,
    operator: BinaryOperator,
) -> bool {
    let left_value_rc = must_rc(left_nc);
    let Some(get_lex) = left_value_rc.as_item::<GetLexAvm2Item>() else {
        return false;
    };
    // Java: constants.getMultiname(idx).equals(
    // getLex.propertyName) -- ported as index
    // equality (documented proxy).
    if must_rc(must_with_item(obj, |item| item.get_through_duplicate(obj)))
        .as_item::<FindPropertyAvm2Item>()
        .is_some()
        && get_lex.multiname_index == multiname.multiname_index
    {
        result_set_compound_value(result, Some(right));
        result_set_compound_operator(result, Some(operator));
    }
    true
}

/// GetProperty compound handling.
fn handle_getprop_compound(
    ctx: &mut InsTranslateCtx,
    obj: ItemId,
    multiname: &FullMultinameAvm2Item,
    result: &mut GraphItem,
    left_nc: ItemId,
    right: ItemId,
    operator: BinaryOperator,
) {
    let left_value_rc = must_rc(left_nc);
    let Some(prop_item) = left_value_rc.as_item::<GetPropertyAvm2Item>() else {
        return;
    };
    if !(objects_value_equals(
        must_with_item(obj, |item| item.get_through_duplicate(obj)),
        with_item(prop_item.object, |item| {
            item.get_through_duplicate(prop_item.object)
        })
        .unwrap_or(prop_item.object),
    ) && objects_value_equals(
        alloc_current(Box::new(multiname.arena_copy())),
        prop_item.property_name,
    )) {
        return;
    }
    result_set_compound_value(result, Some(right));
    result_set_compound_operator(result, Some(operator));

    if let Some(dup) = must_rc(prop_item.object)
        .as_item::<DuplicateItem>()
        .map(DuplicateItem::arena_copy)
        && {
            {
                {
                    ctx.output.last().is_some_and(|id| {
                        current_arena().is_some_and(|arena| {
                            arena
                                .borrow()
                                .get(*id)
                                .as_item::<SetTemporaryItem>()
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

    if let Some(set_prop) = result.downcast_mut::<SetPropertyAvm2Item>()
        && let Some(object_value) = duplicate_source_value(set_prop.object)
    {
        set_prop.object = object_value;
    }
    if let Some(init_prop) = result.downcast_mut::<InitPropertyAvm2Item>()
        && let Some(object_value) = duplicate_source_value(init_prop.object)
    {
        init_prop.object = object_value;
    }
}

/// Alloc'd value behind a duplicate source, if any.
fn duplicate_source_value(object: ItemId) -> Option<ItemId> {
    must_rc(object).as_item::<DuplicateSourceItem>()?;
    with_item(object, |item| item.base().value)
        .unwrap_or_default()
        .map(clone_id)
        .map(alloc_current)
}

// Avm2ConstantPool / LocalDataArea are referenced by
// the trait signatures in scope for readers; keep the
// imports used via the definition helper types.
