// SPDX-License-Identifier: LGPL-3.0-or-later
//! Construct/InitVector absorption segment of
//! `handleSetProperty`, split from `handle` for the
//! line gate (same deviations documented there).

use crate::flash::abc::avm2::instructions::ins_behavior::InsTranslateCtx;
use crate::flash::abc::avm2::model::apply_type_avm2_item::ApplyTypeAvm2Item;
use crate::flash::abc::avm2::model::avm2_item::Avm2Item;
use crate::flash::abc::avm2::model::construct_avm2_item::ConstructAvm2Item;
use crate::flash::abc::avm2::model::init_vector_avm2_item::InitVectorAvm2Item;
use crate::graph::graph_target_item::{GraphTargetItem, objects_value_equals};
use crate::graph::model::duplicate_item::DuplicateItem;
use crate::graph::model::duplicate_source_item::DuplicateSourceItem;

use super::handle::output_tail_set_temp;

/// Construct/InitVector absorption segment. The
/// construct item is cloned for the rewrite (Java
/// mutates the shared item; documented deviation).
pub(super) fn init_vector_segment(
    ctx: &mut InsTranslateCtx,
    obj: &dyn GraphTargetItem,
    value: &dyn GraphTargetItem,
) -> bool {
    let through =
        obj.get_through_duplicate(crate::graph::item_arena::alloc_current(obj.clone_box()));
    let Some(mut construct) = crate::graph::unit_arena::must_rc(through)
        .as_any()
        .downcast_ref::<ConstructAvm2Item>()
        .cloned()
    else {
        return false;
    };
    let is_apply_type = crate::graph::unit_arena::must_rc(construct.object)
        .as_any()
        .downcast_ref::<ApplyTypeAvm2Item>()
        .is_some();
    let is_init_vector = crate::graph::unit_arena::must_rc(construct.object)
        .as_any()
        .downcast_ref::<InitVectorAvm2Item>()
        .is_some();
    if is_apply_type
        && let Some(at) = crate::graph::unit_arena::must_rc(construct.object)
            .as_any()
            .downcast_ref::<ApplyTypeAvm2Item>()
            .cloned()
    {
        construct.args.clear();
        let subtype = at
            .params
            .first()
            .map(|param| crate::graph::item_arena::clone_id(*param));
        if let Some(subtype) = subtype {
            construct.object =
                crate::graph::item_arena::alloc_current(Box::new(InitVectorAvm2Item::new(
                    construct.typed_instruction(),
                    construct.typed_line_start(),
                    crate::graph::item_arena::alloc_current(subtype),
                    vec![crate::graph::item_arena::alloc_current(value.clone_box())],
                )));
        }
        dup_stack_tail(ctx, obj, true);
        return true;
    }
    if is_init_vector {
        crate::graph::item_arena::with_item_mut(construct.object, |item| {
            if let Some(mut iv) = item
                .as_any_mut()
                .downcast_mut::<InitVectorAvm2Item>()
                .cloned()
            {
                iv.arguments
                    .push(crate::graph::item_arena::alloc_current(value.clone_box()));
                construct.object = crate::graph::item_arena::alloc_current(Box::new(iv));
            }
        });
        dup_stack_tail(ctx, obj, false);
        return true;
    }
    false
}

fn dup_stack_tail(ctx: &mut InsTranslateCtx, obj: &dyn GraphTargetItem, move_stack: bool) {
    if obj.as_any().downcast_ref::<DuplicateItem>().is_none() {
        return;
    }
    let peek_is_dup_source = ctx.stack.peek_rc().is_some_and(|peek| {
        peek.as_any()
            .downcast_ref::<DuplicateSourceItem>()
            .is_some()
            && objects_value_equals(
                &**crate::graph::unit_arena::must_rc(peek.get_through_duplicate(
                    crate::graph::item_arena::alloc_current(peek.clone_box()),
                )),
                &**crate::graph::unit_arena::must_rc(obj.get_through_duplicate(
                    crate::graph::item_arena::alloc_current(obj.clone_box()),
                )),
            )
    });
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
        .and_then(|peek| peek.base().value.map(crate::graph::item_arena::clone_id))
    {
        ctx.stack.pop();
        ctx.stack
            .push(crate::graph::item_arena::alloc_current(top_value));
    }
}
