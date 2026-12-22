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

/// Java segment: output tail
/// `SetProperty(Increment/SetLocal(Convert(GetProperty)))`
/// with matching duplicate temps becomes post-inc/dec.
#[expect(
    clippy::too_many_lines,
    reason = "faithful port of the Java TestIncDec6-with-result rewrite"
)]
pub(super) fn splice_set_property(ctx: &mut InsTranslateCtx, reg_id: i32) -> bool {
    let Some(set_prop_clone) = ({
        {
            {
                ctx.output.last().and_then(|id| {
                    crate::graph::item_arena::current_arena().and_then(|arena| {
                        arena
                            .borrow()
                            .get(*id)
                            .as_any()
                            .downcast_ref::<SetPropertyAvm2Item>()
                            .map(crate::flash::abc::avm2::model::set_property_avm2_item::SetPropertyAvm2Item::arena_copy)
                    })
                })
            }
        }
    }) else {
        return false;
    };
    let Some(set_value) = set_prop_clone
        .get_value()
        .map(crate::graph::item_arena::clone_id)
    else {
        return false;
    };
    let is_inc = set_value
        .as_any()
        .downcast_ref::<IncrementAvm2Item>()
        .is_some();
    let is_dec = set_value
        .as_any()
        .downcast_ref::<DecrementAvm2Item>()
        .is_some();
    if !is_inc && !is_dec {
        return false;
    }
    let set_value_rc = set_value
        .base()
        .value
        .and_then(crate::graph::item_arena::item_rc);
    let Some(set_local) = set_value_rc
        .as_deref()
        .and_then(|item| item.as_any().downcast_ref::<SetLocalAvm2Item>())
    else {
        return false;
    };
    if set_local.reg_index != reg_id {
        return false;
    }
    let set_local_clone = set_local.arena_copy();
    let Some(set_local_src) = typed_src_of(&set_local_clone) else {
        return false;
    };
    let Some(code) = ctx.code.clone() else {
        return false;
    };
    let Ok(set_local_ip) = code.adr2pos(set_local_src.get_address()) else {
        return false;
    };
    if usages_of(ctx, set_local_ip).len() != 1 {
        return false;
    }
    let Some(set_local_value) = set_local_clone
        .get_value()
        .map(crate::graph::item_arena::clone_id)
    else {
        return false;
    };
    if set_local_value
        .as_any()
        .downcast_ref::<ConvertAvm2Item>()
        .is_none()
    {
        return false;
    }
    let Some(get_prop) = set_local_value
        .base()
        .value
        .and_then(crate::graph::item_arena::item_rc)
        .and_then(|rc| {
            rc.as_any()
                .downcast_ref::<GetPropertyAvm2Item>()
                .map(crate::flash::abc::avm2::model::get_property_avm2_item::GetPropertyAvm2Item::arena_copy)
        })
    else {
        return false;
    };
    let mut get_prop_clone = get_prop;
    let dup_rc = crate::graph::unit_arena::must_rc(get_prop_clone.object);
    let Some(dup) = dup_rc.as_any().downcast_ref::<DuplicateItem>() else {
        return false;
    };
    let dup_temp = dup.temp_index;
    let ds_rc = crate::graph::unit_arena::must_rc(set_prop_clone.object);
    let Some(ds_temp) = ds_rc
        .as_any()
        .downcast_ref::<DuplicateSourceItem>()
        .map(|item| item.temp_index)
    else {
        return false;
    };
    if ds_temp != dup_temp {
        return false;
    }
    if ctx.output.len() < 2 {
        return false;
    }
    let Some(temp_value) = ({
        {
            {
                ctx.output.get(ctx.output.len() - 2).and_then(|id| {
                    crate::graph::item_arena::current_arena().and_then(|arena| {
                        let arena = arena.borrow();
                        arena
                            .get(*id)
                            .as_any()
                            .downcast_ref::<SetTemporaryItem>()
                            .filter(|st| st.temp_index == dup_temp)
                            .and_then(|st| st.base().value.map(crate::graph::item_arena::clone_id))
                    })
                })
            }
        }
    }) else {
        return false;
    };
    get_prop_clone.object = crate::graph::item_arena::alloc_current(temp_value);
    let inc_src = typed_src_of(set_value.as_ref());
    let inc_line = set_value
        .as_any()
        .downcast_ref::<IncrementAvm2Item>()
        .map_or_else(
            || {
                set_value
                    .as_any()
                    .downcast_ref::<DecrementAvm2Item>()
                    .and_then(crate::flash::abc::avm2::model::avm2_item::Avm2Item::typed_line_start)
            },
            crate::flash::abc::avm2::model::avm2_item::Avm2Item::typed_line_start,
        );
    ctx.output.pop();
    ctx.output.pop();
    ctx.stack.move_to_stack(ctx.output);
    let get_prop_box: Box<dyn GraphTargetItem> = Box::new(get_prop_clone);
    if is_inc {
        ctx.stack.push_auto(
            crate::graph::item_arena::alloc_current(Box::new(PostIncrementAvm2Item::new(
                inc_src,
                inc_line,
                crate::graph::item_arena::alloc_current(get_prop_box),
                Some(crate::graph::item_arena::alloc_current(set_local_value)),
            ))),
            ctx.local_data,
            crate::ir::Dialect::As3,
        );
    } else {
        ctx.stack.push_auto(
            crate::graph::item_arena::alloc_current(Box::new(PostDecrementAvm2Item::new(
                inc_src,
                inc_line,
                crate::graph::item_arena::alloc_current(get_prop_box),
                Some(crate::graph::item_arena::alloc_current(set_local_value)),
            ))),
            ctx.local_data,
            crate::ir::Dialect::As3,
        );
    }
    true
}
