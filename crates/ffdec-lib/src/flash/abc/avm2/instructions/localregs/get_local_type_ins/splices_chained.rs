// SPDX-License-Identifier: LGPL-3.0-or-later
//! GetLocal splice rewrites split from `translate`
//! (same Java segments; see `translate` module doc).

use crate::flash::abc::avm2::instructions::ins_behavior::InsTranslateCtx;
use crate::flash::abc::avm2::model::coerce_avm2_item::CoerceAvm2Item;
use crate::flash::abc::avm2::model::convert_avm2_item::ConvertAvm2Item;
use crate::flash::abc::avm2::model::decrement_avm2_item::DecrementAvm2Item;
use crate::flash::abc::avm2::model::get_property_avm2_item::GetPropertyAvm2Item;
use crate::flash::abc::avm2::model::increment_avm2_item::IncrementAvm2Item;
use crate::flash::abc::avm2::model::operations::pre_decrement_avm2_item::PreDecrementAvm2Item;
use crate::flash::abc::avm2::model::operations::pre_increment_avm2_item::PreIncrementAvm2Item;
use crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
use crate::flash::abc::avm2::model::set_property_avm2_item::SetPropertyAvm2Item;
use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::duplicate_item::DuplicateItem;
use crate::graph::model::duplicate_source_item::DuplicateSourceItem;
use crate::graph::model::set_temporary_item::SetTemporaryItem;
use crate::graph::type_item::TypeItem;

use super::fold_unsigned::usages_of;
use super::typed_src_of;

/// Java chained-assignment segment (active part before
/// the commented-out tail).
#[expect(
    clippy::too_many_lines,
    reason = "faithful port of the Java chained-assignment rewrite"
)]
pub(super) fn splice_chained(ctx: &mut InsTranslateCtx, reg_id: i32) -> bool {
    let Some(set_type_pos) = ({
        {
            {
                ctx.output.iter().rposition(|id| {
                    crate::graph::item_arena::current_arena().is_some_and(|arena| {
                        crate::flash::abc::avm2::model::set_type_avm2_item::is_set_type_item(
                            arena.borrow().get(*id),
                        )
                    })
                })
            }
        }
    }) else {
        return false;
    };
    if set_type_pos != ctx.output.len() - 1 {
        return false;
    }
    let Some(set_item_box) = crate::graph::item_arena::current_arena()
        .map(|arena| arena.borrow_mut().take_or_clone(ctx.output[set_type_pos]))
    else {
        return false;
    };
    let Some(set_value) = set_item_box.base().value else {
        return false;
    };
    let not_coerced = crate::graph::graph_target_item::helpers::not_coerced_no_dup_id(set_value);
    let not_coerced_rc = crate::graph::unit_arena::must_rc(not_coerced);
    let Some(set_local) = not_coerced_rc.as_any().downcast_ref::<SetLocalAvm2Item>() else {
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

    // TestIncDec5 with result (SetProperty form).
    if let Some(set_prop) = set_item_box.as_any().downcast_ref::<SetPropertyAvm2Item>()
        && let Some(set_local_value) = set_local_clone
            .get_value()
            .and_then(crate::graph::item_arena::item_rc)
    {
        let is_inc = set_local_value
            .as_any()
            .downcast_ref::<IncrementAvm2Item>()
            .is_some();
        let is_dec = set_local_value
            .as_any()
            .downcast_ref::<DecrementAvm2Item>()
            .is_some();
        if (is_inc || is_dec)
            && let Some(get_prop) = set_local_value
                .base()
                .value
                .and_then(crate::graph::item_arena::item_rc)
                .and_then(|rc| {
                    rc.as_any()
                        .downcast_ref::<GetPropertyAvm2Item>()
                        .map(crate::flash::abc::avm2::model::get_property_avm2_item::GetPropertyAvm2Item::arena_copy)
                })
        {
            let mut get_prop_clone = get_prop;
            let dup_temp = crate::graph::unit_arena::must_rc(get_prop_clone.object)
                .as_any()
                .downcast_ref::<DuplicateItem>()
                .map(|item| item.temp_index);
            let ds_temp = crate::graph::unit_arena::must_rc(set_prop.object)
                .as_any()
                .downcast_ref::<DuplicateSourceItem>()
                .map(|item| item.temp_index);
            if let (Some(dup_temp), Some(ds_temp)) = (dup_temp, ds_temp)
                && ds_temp == dup_temp
                && ctx.output.len() >= 2
                && let Some(temp_value) = {
                    {
                        {
                            ctx.output
                                .get(ctx.output.len().saturating_sub(2))
                                .and_then(|id| {
                                    crate::graph::item_arena::current_arena().and_then(|arena| {
                                        let arena = arena.borrow();
                                        arena
                                            .get(*id)
                                            .as_any()
                                            .downcast_ref::<SetTemporaryItem>()
                                            .filter(|st| st.temp_index == dup_temp)
                                            .and_then(|st| {
                                                st.base()
                                                    .value
                                                    .map(crate::graph::item_arena::clone_id)
                                            })
                                    })
                                })
                        }
                    }
                }
            {
                get_prop_clone.object = crate::graph::item_arena::alloc_current(temp_value);
                let inc_src = typed_src_of(&**set_local_value);
                let inc_line = set_local_value
                    .as_any()
                    .downcast_ref::<IncrementAvm2Item>()
                    .map_or_else(
                        || {
                            set_local_value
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
                        crate::graph::item_arena::alloc_current(Box::new(
                            PreIncrementAvm2Item::new(
                                inc_src,
                                inc_line,
                                crate::graph::item_arena::alloc_current(get_prop_box),
                                Some(crate::graph::item_arena::alloc_current(Box::new(
                                    TypeItem::number(),
                                ))),
                            ),
                        )),
                        ctx.local_data,
                        crate::ir::Dialect::As3,
                    );
                } else {
                    ctx.stack.push_auto(
                        crate::graph::item_arena::alloc_current(Box::new(
                            PreDecrementAvm2Item::new(
                                inc_src,
                                inc_line,
                                crate::graph::item_arena::alloc_current(get_prop_box),
                                Some(crate::graph::item_arena::alloc_current(Box::new(
                                    TypeItem::number(),
                                ))),
                            ),
                        )),
                        ctx.local_data,
                        crate::ir::Dialect::As3,
                    );
                }
                return true;
            }
        }
    }

    // Transplant the setlocal's value into the set item.
    let mut set_item_box = set_item_box;
    let transplant = set_local_clone
        .get_value()
        .map(crate::graph::item_arena::clone_id);
    if let Some(transplant) = transplant {
        let transplant_id = crate::graph::item_arena::alloc_current(transplant);
        let inner = set_item_box.base_mut().value_mut();
        if let Some(inner_id) = inner
            && crate::graph::item_arena::with_item(inner_id, |item| {
                item.as_any().downcast_ref::<CoerceAvm2Item>().is_some()
                    || item.as_any().downcast_ref::<ConvertAvm2Item>().is_some()
            })
            .unwrap_or(false)
        {
            crate::graph::item_arena::with_item_mut(inner_id, |item| {
                item.base_mut().value = Some(transplant_id);
            });
        } else {
            set_item_box.base_mut().value = Some(transplant_id);
        }
    }
    ctx.output.pop();
    ctx.stack.move_to_stack(ctx.output);
    ctx.stack
        .push(crate::graph::item_arena::alloc_current(set_item_box));
    true
}
