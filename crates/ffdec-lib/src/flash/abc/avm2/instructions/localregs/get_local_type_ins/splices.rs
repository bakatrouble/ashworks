// SPDX-License-Identifier: LGPL-3.0-or-later
//! GetLocal splice rewrites split from `translate`
//! (same Java segments; see `translate` module doc).

use crate::flash::abc::avm2::instructions::ins_behavior::InsTranslateCtx;
use crate::flash::abc::avm2::model::convert_avm2_item::ConvertAvm2Item;
use crate::flash::abc::avm2::model::decrement_avm2_item::DecrementAvm2Item;
use crate::flash::abc::avm2::model::get_property_avm2_item::GetPropertyAvm2Item;
use crate::flash::abc::avm2::model::increment_avm2_item::IncrementAvm2Item;
use crate::flash::abc::avm2::model::post_decrement_avm2_item::PostDecrementAvm2Item;
use crate::flash::abc::avm2::model::post_increment_avm2_item::PostIncrementAvm2Item;
use crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
use crate::flash::abc::avm2::model::set_property_avm2_item::SetPropertyAvm2Item;
use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::duplicate_item::DuplicateItem;
use crate::graph::model::duplicate_source_item::DuplicateSourceItem;
use crate::graph::model::set_temporary_item::SetTemporaryItem;

use super::fold_unsigned::usages_of;
use super::typed_src_of;

pub(super) use super::splices_chained::splice_chained;
use crate::flash::abc::avm2::model::avm2_item::Avm2Item;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::alloc_current;
use crate::graph::item_arena::clone_id;
use crate::graph::item_arena::current_arena;
use crate::graph::item_arena::item_rc;
use crate::graph::unit_arena::must_rc;

/// Java segment: output tail
/// `SetProperty(Increment/SetLocal(Convert(GetProperty)))`
/// with matching duplicate temps becomes post-inc/dec.
pub(super) fn splice_set_property(ctx: &mut InsTranslateCtx, reg_id: i32) -> bool {
    let Some(head) = splice_head(ctx, reg_id) else {
        return false;
    };
    let Some(object_id) = splice_temp_object(ctx, &head.set_prop_clone, head.dup_temp) else {
        return false;
    };
    push_post_incdec(ctx, head, object_id);
    true
}

/// Splice head bundle of [`splice_set_property`].
struct SpliceHead {
    set_prop_clone: SetPropertyAvm2Item,
    set_local_clone: SetLocalAvm2Item,
    get_prop: GetPropertyAvm2Item,
    dup_temp: i32,
}

/// Locates the setlocal/get-property pair behind the
/// output-tail set property.
fn splice_head(ctx: &InsTranslateCtx, reg_id: i32) -> Option<SpliceHead> {
    let set_prop_clone = ctx.output.last().and_then(|id| {
        current_arena().and_then(|arena| {
            arena
                .borrow()
                .get(*id)
                .as_any()
                .downcast_ref::<SetPropertyAvm2Item>()
                .map(SetPropertyAvm2Item::arena_copy)
        })
    })?;
    let set_value = set_prop_clone.get_value().map(clone_id)?;
    let is_inc = set_value
        .as_any()
        .downcast_ref::<IncrementAvm2Item>()
        .is_some();
    let is_dec = set_value
        .as_any()
        .downcast_ref::<DecrementAvm2Item>()
        .is_some();
    if !is_inc && !is_dec {
        return None;
    }
    let set_value_rc = set_value.base().value.and_then(item_rc);
    let set_local = set_value_rc
        .as_deref()
        .and_then(|item| item.as_any().downcast_ref::<SetLocalAvm2Item>())?;
    if set_local.reg_index != reg_id {
        return None;
    }
    let set_local_clone = set_local.arena_copy();
    let set_local_src = typed_src_of(&set_local_clone)?;
    let code = ctx.code.clone()?;
    let set_local_ip = code.adr2pos(set_local_src.get_address()).ok()?;
    if usages_of(ctx, set_local_ip).len() != 1 {
        return None;
    }
    let set_local_value = set_local_clone.get_value().map(clone_id)?;
    let _convert = set_local_value.as_any().downcast_ref::<ConvertAvm2Item>()?;
    let get_prop = set_local_value
        .base()
        .value
        .and_then(item_rc)
        .and_then(|rc| {
            rc.as_any()
                .downcast_ref::<GetPropertyAvm2Item>()
                .map(GetPropertyAvm2Item::arena_copy)
        })?;
    let dup_rc = must_rc(get_prop.object);
    let dup = dup_rc.as_any().downcast_ref::<DuplicateItem>()?;
    let dup_temp = dup.temp_index;
    Some(SpliceHead {
        set_prop_clone,
        set_local_clone,
        get_prop,
        dup_temp,
    })
}

/// Matching duplicate-temp object id for the splice.
fn splice_temp_object(
    ctx: &InsTranslateCtx,
    set_prop_clone: &SetPropertyAvm2Item,
    dup_temp: i32,
) -> Option<ItemId> {
    let ds_rc = must_rc(set_prop_clone.object);
    let ds_temp = ds_rc
        .as_any()
        .downcast_ref::<DuplicateSourceItem>()
        .map(|item| item.temp_index)?;
    if ds_temp != dup_temp {
        return None;
    }
    if ctx.output.len() < 2 {
        return None;
    }
    let temp_value = ctx.output.get(ctx.output.len() - 2).and_then(|id| {
        current_arena().and_then(|arena| {
            let arena = arena.borrow();
            arena
                .get(*id)
                .as_any()
                .downcast_ref::<SetTemporaryItem>()
                .filter(|st| st.temp_index == dup_temp)
                .and_then(|st| st.base().value.map(clone_id))
        })
    })?;
    Some(alloc_current(temp_value))
}

/// Pushes the post-increment/decrement replacement.
fn push_post_incdec(ctx: &mut InsTranslateCtx, head: SpliceHead, object_id: ItemId) {
    let SpliceHead {
        set_prop_clone,
        set_local_clone,
        mut get_prop,
        dup_temp: _,
    } = head;
    get_prop.object = object_id;
    let set_value = set_prop_clone.get_value().map(clone_id);
    let Some(set_value) = set_value else {
        return;
    };
    let is_inc = set_value
        .as_any()
        .downcast_ref::<IncrementAvm2Item>()
        .is_some();
    let set_local_value = set_local_clone.get_value().map(clone_id);
    let Some(set_local_value) = set_local_value else {
        return;
    };
    let inc_src = typed_src_of(set_value.as_ref());
    let inc_line = set_value
        .as_any()
        .downcast_ref::<IncrementAvm2Item>()
        .map_or_else(
            || {
                set_value
                    .as_any()
                    .downcast_ref::<DecrementAvm2Item>()
                    .and_then(Avm2Item::typed_line_start)
            },
            Avm2Item::typed_line_start,
        );
    ctx.output.pop();
    ctx.output.pop();
    ctx.stack.move_to_stack(ctx.output);
    let get_prop_box = Box::new(get_prop);
    if is_inc {
        ctx.stack.push_auto(
            alloc_current(Box::new(PostIncrementAvm2Item::new(
                inc_src,
                inc_line,
                alloc_current(get_prop_box),
                Some(alloc_current(set_local_value)),
            ))),
            ctx.local_data,
            crate::ir::Dialect::As3,
        );
    } else {
        ctx.stack.push_auto(
            alloc_current(Box::new(PostDecrementAvm2Item::new(
                inc_src,
                inc_line,
                alloc_current(get_prop_box),
                Some(alloc_current(set_local_value)),
            ))),
            ctx.local_data,
            crate::ir::Dialect::As3,
        );
    }
}
