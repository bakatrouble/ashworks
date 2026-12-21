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

use super::super::fold_helpers::{inc_dec_inner, type_is, usages_contain_single};

/// Java `foldPostfixPropertyUpdate`.
#[expect(
    clippy::too_many_lines,
    reason = "faithful port of the Java foldPostfixPropertyUpdate guard chain"
)]
pub fn fold_postfix_property_update(
    ctx: &mut InsTranslateCtx,
    obj: &dyn GraphTargetItem,
    name: &FullMultinameAvm2Item,
    value: &dyn GraphTargetItem,
) -> bool {
    // ASC saves the old value on the stack and writes
    // the updated value through a local register.
    let Some(obj_local) = obj.as_any().downcast_ref::<LocalRegAvm2Item>() else {
        return false;
    };
    let Some(loaded) = value.as_any().downcast_ref::<LocalRegAvm2Item>() else {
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
    let Some(original) = ({
        {
            {
                ctx.output.get(start).and_then(|id| {
                    crate::graph::item_arena::current_arena().and_then(|arena| {
                        arena
                            .borrow()
                            .get(*id)
                            .as_any()
                            .downcast_ref::<SetTemporaryItem>()
                            .cloned()
                    })
                })
            }
        }
    }) else {
        return false;
    };
    let old_box = {
        {
            {
                ctx.output.get(start + 1).and_then(|id| {
                    crate::graph::item_arena::current_arena().and_then(|arena| {
                        arena
                            .borrow()
                            .get(*id)
                            .as_any()
                            .downcast_ref::<PushItem>()
                            .and_then(|push| {
                                push.base().value.map(crate::graph::item_arena::clone_id)
                            })
                    })
                })
            }
        }
    };
    let Some(old_value) = old_box
        .as_ref()
        .and_then(|item| item.as_any().downcast_ref::<DuplicateSourceItem>().cloned())
    else {
        return false;
    };
    let Some(saved) = ({
        {
            {
                ctx.output.get(start + 2).and_then(|id| {
                    crate::graph::item_arena::current_arena().and_then(|arena| {
                        arena
                            .borrow()
                            .get(*id)
                            .as_any()
                            .downcast_ref::<SetLocalAvm2Item>()
                            .cloned()
                    })
                })
            }
        }
    }) else {
        return false;
    };
    let Some(update) = saved.base().value.map(crate::graph::item_arena::clone_id) else {
        return false;
    };
    let (Some(saved_src), Some(loaded_src)) =
        (saved.typed_instruction(), loaded.typed_instruction())
    else {
        return false;
    };
    let Some(computed) = loaded
        .computed_value
        .as_ref()
        .map(|item| crate::graph::item_arena::clone_id(*item))
    else {
        return false;
    };
    if saved.reg_index != loaded.reg_index
        || !objects_value_equals(computed.as_ref(), update.as_ref())
    {
        return false;
    }
    let Some((is_increment, inner)) = inc_dec_inner(update.as_ref()) else {
        return false;
    };
    let Some(duplicate) = inner.as_any().downcast_ref::<DuplicateItem>().cloned() else {
        return false;
    };
    let Some(old_value_expression) = original
        .base()
        .value
        .map(crate::graph::item_arena::clone_id)
    else {
        return false;
    };
    let mut property_expression = old_value_expression.clone_box();
    if property_expression
        .as_any()
        .downcast_ref::<ConvertAvm2Item>()
        .is_some()
        && type_is(
            &**crate::graph::unit_arena::must_rc(property_expression.return_type()),
            &TypeItem::number(),
        )
        && let Some(inner_value) = property_expression
            .base()
            .value
            .map(crate::graph::item_arena::clone_id)
    {
        property_expression = inner_value;
    }
    let Some(property) = property_expression
        .as_any()
        .downcast_ref::<GetPropertyAvm2Item>()
        .cloned()
    else {
        return false;
    };
    let number_type = update.return_type();
    let integer_update = type_is(
        &**crate::graph::unit_arena::must_rc(number_type),
        &TypeItem::int(),
    ) && type_is(
        &**crate::graph::unit_arena::must_rc(property.return_type()),
        &TypeItem::int(),
    );
    let number_update = type_is(
        &**crate::graph::unit_arena::must_rc(number_type),
        &TypeItem::number(),
    ) && type_is(
        &**crate::graph::unit_arena::must_rc(old_value_expression.return_type()),
        &TypeItem::number(),
    );
    let object_matches = obj_local
        .computed_value
        .as_ref()
        .is_some_and(|computed_value| {
            objects_value_equals(
                &**crate::graph::unit_arena::must_rc(property.object),
                &**crate::graph::unit_arena::must_rc(*computed_value),
            )
        });
    if duplicate.temp_index != original.temp_index
        || old_value.temp_index != original.temp_index
        || !objects_value_equals(
            &**crate::graph::unit_arena::must_rc(duplicate.get_through_duplicate(
                crate::graph::item_arena::alloc_current(duplicate.clone_box()),
            )),
            old_value_expression.as_ref(),
        )
        || !objects_value_equals(
            &**crate::graph::unit_arena::must_rc(old_value.get_through_duplicate(
                crate::graph::item_arena::alloc_current(old_value.clone_box()),
            )),
            old_value_expression.as_ref(),
        )
        || crate::graph::item_arena::with_item(property.object, |item| {
            item.as_any()
                .downcast_ref::<FindPropertyAvm2Item>()
                .is_none()
        })
        .unwrap_or_default()
        || !object_matches
        || !objects_value_equals(
            name,
            &**crate::graph::unit_arena::must_rc(property.property_name),
        )
        || !(integer_update || number_update)
    {
        return false;
    }
    if !usages_contain_single(ctx, &saved_src, &loaded_src) {
        return false;
    }

    for _ in start..ctx.output.len() {
        ctx.output.pop();
    }
    ctx.stack.move_to_stack(ctx.output);
    let update_src = update
        .as_any()
        .downcast_ref::<IncrementAvm2Item>()
        .map_or_else(
            || {
                update
                    .as_any()
                    .downcast_ref::<DecrementAvm2Item>()
                    .and_then(Avm2Item::typed_instruction)
            },
            crate::flash::abc::avm2::model::avm2_item::Avm2Item::typed_instruction,
        );
    let update_line = update
        .as_any()
        .downcast_ref::<IncrementAvm2Item>()
        .map_or_else(
            || {
                update
                    .as_any()
                    .downcast_ref::<DecrementAvm2Item>()
                    .and_then(Avm2Item::typed_line_start)
            },
            crate::flash::abc::avm2::model::avm2_item::Avm2Item::typed_line_start,
        );
    if is_increment {
        ctx.stack
            .push(crate::graph::item_arena::alloc_current(Box::new(
                PostIncrementAvm2Item::new(
                    update_src,
                    update_line,
                    crate::graph::item_arena::alloc_current(Box::new(property)),
                    Some(crate::graph::item_arena::alloc_current(
                        crate::graph::item_arena::clone_id(number_type),
                    )),
                ),
            )));
    } else {
        ctx.stack
            .push(crate::graph::item_arena::alloc_current(Box::new(
                PostDecrementAvm2Item::new(
                    update_src,
                    update_line,
                    crate::graph::item_arena::alloc_current(Box::new(property)),
                    Some(crate::graph::item_arena::alloc_current(
                        crate::graph::item_arena::clone_id(number_type),
                    )),
                ),
            )));
    }
    true
}
