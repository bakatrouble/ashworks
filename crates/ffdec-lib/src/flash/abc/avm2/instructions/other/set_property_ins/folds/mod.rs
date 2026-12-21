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
#[expect(
    clippy::too_many_lines,
    clippy::similar_names,
    clippy::expect_used,
    reason = "faithful port of the Java foldPrefixPropertyUpdate guard chain; unit arena installed by translate entry points"
)]
pub fn fold_prefix_property_update(
    ctx: &mut InsTranslateCtx,
    obj: &dyn GraphTargetItem,
    name: &FullMultinameAvm2Item,
    value: &dyn GraphTargetItem,
) -> bool {
    // ASC duplicates the increment result before
    // storing it in a temporary register.
    let Some(obj_local) = obj.as_any().downcast_ref::<LocalRegAvm2Item>() else {
        return false;
    };
    let Some(loaded) = value.as_any().downcast_ref::<LocalRegAvm2Item>() else {
        return false;
    };
    if ctx.stack.is_empty() || name.name.is_some() || name.namespace.is_some() {
        return false;
    }
    let Some(saved) = ctx
        .stack
        .peek_rc()
        .as_ref()
        .and_then(|peek| peek.as_any().downcast_ref::<SetLocalAvm2Item>().cloned())
    else {
        return false;
    };
    let Some(update) = saved.base().value else {
        return false;
    };
    let (Some(saved_src), Some(loaded_src)) =
        (saved.typed_instruction(), loaded.typed_instruction())
    else {
        return false;
    };
    let Some(computed) = loaded.computed_value else {
        return false;
    };
    if !saved.directly_caused_by_dup
        || saved.reg_index != loaded.reg_index
        || !objects_value_equals(
            &**crate::graph::unit_arena::must_rc(
                crate::graph::item_arena::with_item(computed, |item| {
                    item.get_through_duplicate(computed)
                })
                .expect("unit arena installed"),
            ),
            &**crate::graph::unit_arena::must_rc(update),
        )
    {
        return false;
    }
    let update_rc = crate::graph::unit_arena::must_rc(update);
    let Some((is_increment, inner)) = inc_dec_inner(&**update_rc) else {
        return false;
    };
    let inner_rc = crate::graph::unit_arena::must_rc(inner);
    let Some(property) = inner_rc
        .as_any()
        .downcast_ref::<GetPropertyAvm2Item>()
        .cloned()
    else {
        return false;
    };
    // uint prefix updates keep a Number result on the
    // stack and coerce only the value stored back.
    let number_type = crate::graph::item_arena::with_item(update, |item| item.return_type())
        .expect("unit arena installed");
    let property_object_is_find = crate::graph::unit_arena::must_rc(property.object)
        .as_any()
        .downcast_ref::<FindPropertyAvm2Item>()
        .is_some();
    let object_matches = obj_local
        .computed_value
        .as_ref()
        .is_some_and(|computed_value| {
            objects_value_equals(
                &**crate::graph::unit_arena::must_rc(property.object),
                &**crate::graph::unit_arena::must_rc(*computed_value),
            )
        });
    let type_matches = boxes_type_eq(
        &**crate::graph::unit_arena::must_rc(number_type),
        &**crate::graph::unit_arena::must_rc(property.return_type()),
    ) || (type_is(
        &**crate::graph::unit_arena::must_rc(number_type),
        &TypeItem::number(),
    ) && type_is(
        &**crate::graph::unit_arena::must_rc(property.return_type()),
        &TypeItem::uint(),
    ));
    if !property_object_is_find
        || !object_matches
        || !objects_value_equals(
            name,
            &**crate::graph::unit_arena::must_rc(property.property_name),
        )
        || !type_matches
    {
        return false;
    }
    if !usages_contain_single(ctx, &saved_src, &loaded_src) {
        return false;
    }

    let update_src = update_rc
        .as_any()
        .downcast_ref::<IncrementAvm2Item>()
        .map_or_else(
            || {
                update_rc
                    .as_any()
                    .downcast_ref::<DecrementAvm2Item>()
                    .and_then(Avm2Item::typed_instruction)
            },
            crate::flash::abc::avm2::model::avm2_item::Avm2Item::typed_instruction,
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
            crate::flash::abc::avm2::model::avm2_item::Avm2Item::typed_line_start,
        );
    ctx.stack.pop();
    if is_increment {
        ctx.stack
            .push(crate::graph::item_arena::alloc_current(Box::new(
                PreIncrementAvm2Item::new(
                    update_src,
                    update_line,
                    crate::graph::item_arena::alloc_current(Box::new(property)),
                    Some(number_type),
                ),
            )));
    } else {
        ctx.stack
            .push(crate::graph::item_arena::alloc_current(Box::new(
                PreDecrementAvm2Item::new(
                    update_src,
                    update_line,
                    crate::graph::item_arena::alloc_current(Box::new(property)),
                    Some(number_type),
                ),
            )));
    }
    true
}

mod fold_postfix;
pub use fold_postfix::fold_postfix_property_update;
