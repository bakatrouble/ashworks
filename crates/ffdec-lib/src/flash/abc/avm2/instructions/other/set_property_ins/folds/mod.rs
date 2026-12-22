// SPDX-License-Identifier: LGPL-3.0-or-later
//! `foldPrefixPropertyUpdate` /
//! `foldPostfixPropertyUpdate` split from
//! `handleSetProperty` (InstructionDefinition.java
//! lines 1413-1509). Java identity (`==`/`!=`) checks
//! on shared items port as structural value equality
//! (documented clone deviation, as elsewhere).

use crate::flash::abc::avm2::instructions::ins_behavior::InsTranslateCtx;
use crate::flash::abc::avm2::model::avm2_item::Avm2Item;
use crate::flash::abc::avm2::model::decrement_avm2_item::DecrementAvm2Item;
use crate::flash::abc::avm2::model::find_property_avm2_item::FindPropertyAvm2Item;
use crate::flash::abc::avm2::model::full_multiname_avm2_item::FullMultinameAvm2Item;
use crate::flash::abc::avm2::model::get_property_avm2_item::GetPropertyAvm2Item;
use crate::flash::abc::avm2::model::increment_avm2_item::IncrementAvm2Item;
use crate::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
use crate::flash::abc::avm2::model::operations::pre_decrement_avm2_item::PreDecrementAvm2Item;
use crate::flash::abc::avm2::model::operations::pre_increment_avm2_item::PreIncrementAvm2Item;
use crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
use crate::graph::graph_target_item::{GraphTargetItem, objects_value_equals};
use crate::graph::type_item::TypeItem;

use super::fold_helpers::{boxes_type_eq, inc_dec_inner, type_is, usages_contain_single};

/// Java `foldPrefixPropertyUpdate`.
pub fn fold_prefix_property_update(
    ctx: &mut InsTranslateCtx,
    obj: ItemId,
    name: &FullMultinameAvm2Item,
    value: ItemId,
) -> bool {
    // ASC duplicates the increment result before
    // storing it in a temporary register.
    let obj_rc = must_rc(obj);
    let Some(obj_local) = obj_rc.as_any().downcast_ref::<LocalRegAvm2Item>() else {
        return false;
    };
    let value_rc = must_rc(value);
    let Some(loaded) = value_rc.as_any().downcast_ref::<LocalRegAvm2Item>() else {
        return false;
    };
    let Some(m) = fold_prefix_match(ctx, obj_local, loaded, name) else {
        return false;
    };
    ctx.stack.pop();
    if m.is_increment {
        ctx.stack
            .push(alloc_current(Box::new(PreIncrementAvm2Item::new(
                m.update_source,
                m.update_line,
                alloc_current(Box::new(m.property)),
                Some(m.number_type),
            ))));
    } else {
        ctx.stack
            .push(alloc_current(Box::new(PreDecrementAvm2Item::new(
                m.update_source,
                m.update_line,
                alloc_current(Box::new(m.property)),
                Some(m.number_type),
            ))));
    }
    true
}

/// Matched prefix-update parts of
/// [`fold_prefix_property_update`].
struct FoldPrefixMatch {
    is_increment: bool,
    property: GetPropertyAvm2Item,
    number_type: ItemId,
    update_source: Option<Rc<Avm2Instruction>>,
    update_line: Option<Rc<Avm2Instruction>>,
}

/// Gate phase of [`fold_prefix_property_update`].
fn fold_prefix_match(
    ctx: &mut InsTranslateCtx,
    obj_local: &LocalRegAvm2Item,
    loaded: &LocalRegAvm2Item,
    name: &FullMultinameAvm2Item,
) -> Option<FoldPrefixMatch> {
    if ctx.stack.is_empty() || name.name.is_some() || name.namespace.is_some() {
        return None;
    }
    let saved = ctx.stack.peek_rc().as_ref().and_then(|peek| {
        peek.as_any()
            .downcast_ref::<SetLocalAvm2Item>()
            .map(SetLocalAvm2Item::arena_copy)
    })?;
    let update = saved.base().value?;
    let (Some(saved_src), Some(loaded_src)) =
        (saved.typed_instruction(), loaded.typed_instruction())
    else {
        return None;
    };
    let computed = loaded.computed_value?;
    if !saved.directly_caused_by_dup
        || saved.reg_index != loaded.reg_index
        || !objects_value_equals(
            must_with_item(computed, |item| item.get_through_duplicate(computed)),
            update,
        )
    {
        return None;
    }
    let update_rc = must_rc(update);
    let (is_increment, inner) = inc_dec_inner(update)?;
    let inner_rc = must_rc(inner);
    let property = inner_rc
        .as_any()
        .downcast_ref::<GetPropertyAvm2Item>()
        .map(GetPropertyAvm2Item::arena_copy)?;
    // uint prefix updates keep a Number result on the
    // stack and coerce only the value stored back.
    let number_type = must_with_item(update, |item| item.return_type(update));
    let property_object_is_find = must_rc(property.object)
        .as_any()
        .downcast_ref::<FindPropertyAvm2Item>()
        .is_some();
    let object_matches = obj_local
        .computed_value
        .as_ref()
        .is_some_and(|computed_value| objects_value_equals(property.object, *computed_value));
    let type_matches = boxes_type_eq(number_type, property.return_type(inner))
        || (type_is(number_type, &TypeItem::number())
            && type_is(property.return_type(inner), &TypeItem::uint()));
    if !property_object_is_find
        || !object_matches
        || !objects_value_equals(
            alloc_current(Box::new(name.arena_copy())),
            property.property_name,
        )
        || !type_matches
    {
        return None;
    }
    if !usages_contain_single(ctx, &saved_src, &loaded_src) {
        return None;
    }

    let update_source = update_rc
        .as_any()
        .downcast_ref::<IncrementAvm2Item>()
        .map_or_else(
            || {
                update_rc
                    .as_any()
                    .downcast_ref::<DecrementAvm2Item>()
                    .and_then(Avm2Item::typed_instruction)
            },
            Avm2Item::typed_instruction,
        );
    let update_line = update_rc
        .as_any()
        .downcast_ref::<IncrementAvm2Item>()
        .map_or_else(
            || {
                update_rc
                    .as_any()
                    .downcast_ref::<DecrementAvm2Item>()
                    .and_then(Avm2Item::typed_line_start)
            },
            Avm2Item::typed_line_start,
        );
    Some(FoldPrefixMatch {
        is_increment,
        property,
        number_type,
        update_source,
        update_line,
    })
}

use std::rc::Rc;

use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;

mod fold_postfix;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::alloc_current;
use crate::graph::item_arena::must_with_item;
use crate::graph::unit_arena::must_rc;
pub use fold_postfix::fold_postfix_property_update;
