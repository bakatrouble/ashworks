// SPDX-License-Identifier: LGPL-3.0-or-later
//! `foldPrefixPropertyUpdate` /
//! `foldPostfixPropertyUpdate` split from
//! `handleSetProperty` (InstructionDefinition.java
//! lines 1413-1509). Java identity (`==`/`!=`) checks
//! on shared items port as structural value equality
//! (documented clone deviation, as elsewhere).

use crate::flash::abc::avm2::instructions::ins_behavior::InsTranslateCtx;
use crate::flash::abc::avm2::model::avm2_item::Avm2Item;
use crate::flash::abc::avm2::model::convert_avm2_item::ConvertAvm2Item;
use crate::flash::abc::avm2::model::decrement_avm2_item::DecrementAvm2Item;
use crate::flash::abc::avm2::model::find_property_avm2_item::FindPropertyAvm2Item;
use crate::flash::abc::avm2::model::full_multiname_avm2_item::FullMultinameAvm2Item;
use crate::flash::abc::avm2::model::get_property_avm2_item::GetPropertyAvm2Item;
use crate::flash::abc::avm2::model::increment_avm2_item::IncrementAvm2Item;
use crate::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
use crate::flash::abc::avm2::model::post_decrement_avm2_item::PostDecrementAvm2Item;
use crate::flash::abc::avm2::model::post_increment_avm2_item::PostIncrementAvm2Item;
use crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
use crate::graph::graph_target_item::{GraphTargetItem, objects_value_equals};
use crate::graph::model::duplicate_item::DuplicateItem;
use crate::graph::model::duplicate_source_item::DuplicateSourceItem;
use crate::graph::model::push_item::PushItem;
use crate::graph::model::set_temporary_item::SetTemporaryItem;
use crate::graph::type_item::TypeItem;

use std::rc::Rc;

use super::super::fold_helpers::{inc_dec_inner, type_is, usages_contain_single};
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::ItemRc;
use crate::graph::item_arena::alloc_current;
use crate::graph::item_arena::current_arena;
use crate::graph::item_arena::must_with_item;
use crate::graph::item_arena::with_item;
use crate::graph::unit_arena::must_rc;

/// Java `foldPostfixPropertyUpdate`.
pub fn fold_postfix_property_update(
    ctx: &mut InsTranslateCtx,
    obj: ItemId,
    name: &FullMultinameAvm2Item,
    value: ItemId,
) -> bool {
    // ASC saves the old value on the stack and writes
    // the updated value through a local register.
    let obj_rc = must_rc(obj);
    let Some(obj_local) = obj_rc.as_any().downcast_ref::<LocalRegAvm2Item>() else {
        return false;
    };
    let value_rc = must_rc(value);
    let Some(loaded) = value_rc.as_any().downcast_ref::<LocalRegAvm2Item>() else {
        return false;
    };
    if !ctx.stack.is_empty()
        || ctx.output.len() < 3
        || name.name.is_some()
        || name.namespace.is_some()
    {
        return false;
    }
    let start = ctx.output.len() - 3;
    let Some(tail) = fold_postfix_tail(ctx, start, loaded) else {
        return false;
    };
    let FoldTail {
        original,
        old_box,
        old_value,
        update,
        saved_src,
        loaded_src,
    } = tail;
    let Some(inner_parts) = fold_postfix_property(&original, update) else {
        return false;
    };
    let FoldPropertyInner {
        is_increment,
        inner,
        duplicate,
        old_value_expression,
        property,
        update_rc,
    } = inner_parts;
    let number_type = must_with_item(update, |item| item.return_type(update));
    let integer_update = type_is(number_type, &TypeItem::int())
        && type_is(property.return_type(inner), &TypeItem::int());
    let number_update = type_is(number_type, &TypeItem::number())
        && type_is(
            must_with_item(old_value_expression, |item| {
                item.return_type(old_value_expression)
            }),
            &TypeItem::number(),
        );
    let object_matches = obj_local
        .computed_value
        .as_ref()
        .is_some_and(|computed_value| objects_value_equals(property.object, *computed_value));
    if duplicate.temp_index != original.temp_index
        || old_value.temp_index != original.temp_index
        || !objects_value_equals(duplicate.get_through_duplicate(inner), old_value_expression)
        || !objects_value_equals(
            old_value.get_through_duplicate(crate::helpers::expect_some(
                old_box,
                "old value id present",
            )),
            old_value_expression,
        )
        || with_item(property.object, |item| {
            item.as_any()
                .downcast_ref::<FindPropertyAvm2Item>()
                .is_none()
        })
        .unwrap_or_default()
        || !object_matches
        || !objects_value_equals(
            alloc_current(Box::new(name.arena_copy())),
            property.property_name,
        )
        || !(integer_update || number_update)
    {
        return false;
    }
    if !usages_contain_single(ctx, &saved_src, &loaded_src) {
        return false;
    }

    fold_postfix_emit(ctx, start, &update_rc, is_increment, property, number_type);
    true
}

/// Output-tail bundle of [`fold_postfix_property_update`].
struct FoldTail {
    original: SetTemporaryItem,
    old_box: Option<ItemId>,
    old_value: DuplicateSourceItem,
    update: ItemId,
    saved_src: Rc<Avm2Instruction>,
    loaded_src: Rc<Avm2Instruction>,
}

/// Tail-3 extraction of [`fold_postfix_property_update`].
fn fold_postfix_tail(
    ctx: &InsTranslateCtx,
    start: usize,
    loaded: &LocalRegAvm2Item,
) -> Option<FoldTail> {
    let original = ({
        {
            {
                ctx.output.get(start).and_then(|id| {
                    current_arena().and_then(|arena| {
                        arena
                            .borrow()
                            .get(*id)
                            .as_any()
                            .downcast_ref::<SetTemporaryItem>()
                            .map(SetTemporaryItem::arena_copy)
                    })
                })
            }
        }
    })?;
    let old_box = {
        {
            {
                ctx.output.get(start + 1).and_then(|id| {
                    current_arena().and_then(|arena| {
                        arena
                            .borrow()
                            .get(*id)
                            .as_any()
                            .downcast_ref::<PushItem>()
                            .and_then(|push| push.base().value)
                    })
                })
            }
        }
    };
    let old_value = old_box.and_then(|old_id| {
        must_rc(old_id)
            .as_any()
            .downcast_ref::<DuplicateSourceItem>()
            .map(DuplicateSourceItem::arena_copy)
    })?;
    let saved = ({
        {
            {
                ctx.output.get(start + 2).and_then(|id| {
                    current_arena().and_then(|arena| {
                        arena
                            .borrow()
                            .get(*id)
                            .as_any()
                            .downcast_ref::<SetLocalAvm2Item>()
                            .map(SetLocalAvm2Item::arena_copy)
                    })
                })
            }
        }
    })?;
    let update = saved.base().value?;
    let (saved_src, loaded_src) = (saved.typed_instruction()?, loaded.typed_instruction()?);
    let computed = loaded.computed_value?;
    if saved.reg_index != loaded.reg_index || !objects_value_equals(computed, update) {
        return None;
    }
    Some(FoldTail {
        original,
        old_box,
        old_value,
        update,
        saved_src,
        loaded_src,
    })
}

/// Inner-property bundle of [`fold_postfix_property_update`].
struct FoldPropertyInner {
    is_increment: bool,
    inner: ItemId,
    duplicate: DuplicateItem,
    old_value_expression: ItemId,
    property: GetPropertyAvm2Item,
    update_rc: ItemRc,
}

/// Inner/property extraction of
/// [`fold_postfix_property_update`].
fn fold_postfix_property(original: &SetTemporaryItem, update: ItemId) -> Option<FoldPropertyInner> {
    let update_rc = must_rc(update);
    let (is_increment, inner) = inc_dec_inner(update)?;
    let inner_rc = must_rc(inner);
    let duplicate = inner_rc
        .as_any()
        .downcast_ref::<DuplicateItem>()
        .map(DuplicateItem::arena_copy)?;
    let old_value_expression = original.base().value?;
    let mut property_expression = old_value_expression;
    {
        let pe_rc = must_rc(property_expression);
        if pe_rc.as_any().downcast_ref::<ConvertAvm2Item>().is_some()
            && type_is(
                must_with_item(property_expression, |item| {
                    item.return_type(property_expression)
                }),
                &TypeItem::number(),
            )
            && let Some(inner_value) = pe_rc.base().value
        {
            property_expression = inner_value;
        }
    }
    let pe_rc = must_rc(property_expression);
    let property = pe_rc
        .as_any()
        .downcast_ref::<GetPropertyAvm2Item>()
        .map(GetPropertyAvm2Item::arena_copy)?;
    Some(FoldPropertyInner {
        is_increment,
        inner,
        duplicate,
        old_value_expression,
        property,
        update_rc,
    })
}

/// Emit phase of [`fold_postfix_property_update`].
fn fold_postfix_emit(
    ctx: &mut InsTranslateCtx,
    start: usize,
    update_rc: &ItemRc,
    is_increment: bool,
    property: GetPropertyAvm2Item,
    number_type: ItemId,
) {
    for _ in start..ctx.output.len() {
        ctx.output.pop();
    }
    ctx.stack.move_to_stack(ctx.output);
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
    if is_increment {
        ctx.stack
            .push(alloc_current(Box::new(PostIncrementAvm2Item::new(
                update_source,
                update_line,
                alloc_current(Box::new(property)),
                Some(number_type),
            ))));
    } else {
        ctx.stack
            .push(alloc_current(Box::new(PostDecrementAvm2Item::new(
                update_source,
                update_line,
                alloc_current(Box::new(property)),
                Some(number_type),
            ))));
    }
}
