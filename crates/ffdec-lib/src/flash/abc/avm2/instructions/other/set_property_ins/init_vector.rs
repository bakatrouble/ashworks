// SPDX-License-Identifier: LGPL-3.0-or-later
//! Construct/InitVector absorption segment of
//! `handleSetProperty`, split from `handle` for the
//! line gate (same deviations documented there).

use crate::flash::abc::avm2::instructions::ins_behavior::InsTranslateCtx;
use crate::flash::abc::avm2::model::apply_type_avm2_item::ApplyTypeAvm2Item;
use crate::flash::abc::avm2::model::avm2_item::Avm2Item;
use crate::flash::abc::avm2::model::construct_avm2_item::ConstructAvm2Item;
use crate::flash::abc::avm2::model::init_vector_avm2_item::InitVectorAvm2Item;
use crate::graph::graph_target_item::objects_value_equals;
use crate::graph::model::duplicate_item::DuplicateItem;
use crate::graph::model::duplicate_source_item::DuplicateSourceItem;

use super::handle::output_tail_set_temp;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::alloc_current;
use crate::graph::item_arena::with_item;
use crate::graph::item_arena::with_item_mut;
use crate::graph::unit_arena::must_rc;

/// Construct/InitVector absorption segment. The
/// construct item is cloned for the rewrite (Java
/// mutates the shared item; documented deviation).
#[expect(
    clippy::expect_used,
    reason = "unit arena installed by translate entry points"
)]
pub(super) fn init_vector_segment(ctx: &mut InsTranslateCtx, obj: ItemId, value: ItemId) -> bool {
    let through =
        with_item(obj, |item| item.get_through_duplicate(obj)).expect("unit arena installed");
    let Some(mut construct) = must_rc(through)
        .as_any()
        .downcast_ref::<ConstructAvm2Item>()
        .map(ConstructAvm2Item::arena_copy)
    else {
        return false;
    };
    let is_apply_type = must_rc(construct.object)
        .as_any()
        .downcast_ref::<ApplyTypeAvm2Item>()
        .is_some();
    let is_init_vector = must_rc(construct.object)
        .as_any()
        .downcast_ref::<InitVectorAvm2Item>()
        .is_some();
    if is_apply_type
        && let Some(at) = must_rc(construct.object)
            .as_any()
            .downcast_ref::<ApplyTypeAvm2Item>()
            .map(ApplyTypeAvm2Item::arena_copy)
    {
        construct.args.clear();
        let subtype = at.params.first().copied();
        if let Some(subtype) = subtype {
            construct.object = alloc_current(Box::new(InitVectorAvm2Item::new(
                construct.typed_instruction(),
                construct.typed_line_start(),
                subtype,
                vec![value],
            )));
        }
        dup_stack_tail(ctx, obj, true);
        return true;
    }
    if is_init_vector {
        with_item_mut(construct.object, |item| {
            if let Some(mut iv) = item
                .as_any_mut()
                .downcast_mut::<InitVectorAvm2Item>()
                .map(|v| v.arena_copy())
            {
                iv.arguments.push(value);
                construct.object = alloc_current(Box::new(iv));
            }
        });
        dup_stack_tail(ctx, obj, false);
        return true;
    }
    false
}

#[expect(
    clippy::expect_used,
    reason = "unit arena installed by translate entry points"
)]
fn dup_stack_tail(ctx: &mut InsTranslateCtx, obj: ItemId, move_stack: bool) {
    let obj_rc = must_rc(obj);
    if obj_rc.as_any().downcast_ref::<DuplicateItem>().is_none() {
        return;
    }
    let peek_is_dup_source = ctx
        .stack
        .with_peek(|peek_id| {
            with_item(peek_id, |peek| {
                peek.as_any()
                    .downcast_ref::<DuplicateSourceItem>()
                    .is_some()
                    && objects_value_equals(
                        peek.get_through_duplicate(peek_id),
                        with_item(obj, |item| item.get_through_duplicate(obj))
                            .expect("unit arena installed"),
                    )
            })
            .expect("unit arena installed")
        })
        .unwrap_or_default();
    if !peek_is_dup_source {
        return;
    }
    let ds_temp = ctx
        .stack
        .peek_rc()
        .as_ref()
        .and_then(|peek| peek.as_any().downcast_ref::<DuplicateSourceItem>())
        .map(|ds| ds.temp_index);
    if let Some(set_temp) = output_tail_set_temp(ctx)
        && Some(set_temp.temp_index) == ds_temp
    {
        ctx.output.pop();
        if move_stack {
            ctx.stack.move_to_stack(ctx.output);
        }
    }
    if let Some(top_value) = ctx
        .stack
        .peek_rc()
        .as_ref()
        .and_then(|peek| peek.base().value)
    {
        ctx.stack.pop();
        ctx.stack.push(top_value);
    }
}
