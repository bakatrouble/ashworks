// SPDX-License-Identifier: LGPL-3.0-or-later
//! Dup-segment helpers split from `handle` for the
//! layout limit.

use crate::flash::abc::avm2::instructions::ins_behavior::InsTranslateCtx;
use crate::flash::abc::avm2::model::convert_avm2_item::ConvertAvm2Item;
use crate::flash::abc::avm2::model::get_property_avm2_item::GetPropertyAvm2Item;
use crate::flash::abc::avm2::model::operations::pre_decrement_avm2_item::PreDecrementAvm2Item;
use crate::flash::abc::avm2::model::operations::pre_increment_avm2_item::PreIncrementAvm2Item;
use crate::flash::abc::avm2::model::post_decrement_avm2_item::PostDecrementAvm2Item;
use crate::flash::abc::avm2::model::post_increment_avm2_item::PostIncrementAvm2Item;
use crate::graph::graph_target_item::{GraphTargetItem, objects_value_equals};
use crate::graph::model::duplicate_item::DuplicateItem;
use crate::graph::model::duplicate_source_item::DuplicateSourceItem;
use crate::graph::type_item::TypeItem;

use super::handle::{inc_dec, output_tail_set_temp, typed_src_line};

/// TestIncDec5 no-result AIR (value is Inc/Dec of a
/// GetProperty whose object duplicates `obj`).
pub(super) fn seg_dup_direct(
    ctx: &mut InsTranslateCtx,
    value: &dyn GraphTargetItem,
    obj: &dyn GraphTargetItem,
) -> bool {
    let Some((is_increment, inner)) = inc_dec(value) else {
        return false;
    };
    let Some(mut get_prop) = inner
        .as_any()
        .downcast_ref::<GetPropertyAvm2Item>()
        .cloned()
    else {
        return false;
    };
    let Some(dup) = crate::graph::unit_arena::must_rc(get_prop.object)
        .as_any()
        .downcast_ref::<DuplicateItem>()
        .cloned()
    else {
        return false;
    };
    if obj.as_any().downcast_ref::<DuplicateSourceItem>().is_none()
        || !objects_value_equals(
            &**crate::graph::unit_arena::must_rc(
                dup.get_through_duplicate(crate::graph::item_arena::alloc_current(dup.clone_box())),
            ),
            &**crate::graph::unit_arena::must_rc(
                obj.get_through_duplicate(crate::graph::item_arena::alloc_current(obj.clone_box())),
            ),
        )
    {
        return false;
    }
    let Some(set_temp) = output_tail_set_temp(ctx) else {
        return false;
    };
    if set_temp.temp_index != dup.temp_index {
        return false;
    }
    ctx.output.pop();
    if let Some(temp_value) = set_temp
        .base()
        .value
        .map(crate::graph::item_arena::clone_id)
    {
        get_prop.object = crate::graph::item_arena::alloc_current(temp_value);
    }
    let (src, line) = typed_src_line(value);
    let type_item = inner.return_type();
    if is_increment {
        ctx.stack.add_to_output(Box::new(PreIncrementAvm2Item::new(
            src,
            line,
            crate::graph::item_arena::alloc_current(Box::new(get_prop)),
            Some(crate::graph::item_arena::alloc_current(
                crate::graph::item_arena::clone_id(type_item),
            )),
        )));
    } else {
        ctx.stack.add_to_output(Box::new(PreDecrementAvm2Item::new(
            src,
            line,
            crate::graph::item_arena::alloc_current(Box::new(get_prop)),
            Some(crate::graph::item_arena::alloc_current(
                crate::graph::item_arena::clone_id(type_item),
            )),
        )));
    }
    true
}

/// TestIncDec6 no-result AIR (value is
/// Inc/Dec(Convert(GetProperty(...)))).
pub(super) fn seg_dup_convert(
    ctx: &mut InsTranslateCtx,
    value: &dyn GraphTargetItem,
    obj: &dyn GraphTargetItem,
) -> bool {
    let Some((is_increment, inner)) = inc_dec(value) else {
        return false;
    };
    let Some(convert) = inner.as_any().downcast_ref::<ConvertAvm2Item>() else {
        return false;
    };
    let Some(inner2) = convert.base().value.map(crate::graph::item_arena::clone_id) else {
        return false;
    };
    let Some(mut get_prop) = inner2
        .as_any()
        .downcast_ref::<GetPropertyAvm2Item>()
        .cloned()
    else {
        return false;
    };
    let Some(dup) = crate::graph::unit_arena::must_rc(get_prop.object)
        .as_any()
        .downcast_ref::<DuplicateItem>()
        .cloned()
    else {
        return false;
    };
    if obj.as_any().downcast_ref::<DuplicateSourceItem>().is_none()
        || !objects_value_equals(
            &**crate::graph::unit_arena::must_rc(
                dup.get_through_duplicate(crate::graph::item_arena::alloc_current(dup.clone_box())),
            ),
            &**crate::graph::unit_arena::must_rc(
                obj.get_through_duplicate(crate::graph::item_arena::alloc_current(obj.clone_box())),
            ),
        )
    {
        return false;
    }
    let Some(set_temp) = output_tail_set_temp(ctx) else {
        return false;
    };
    if set_temp.temp_index != dup.temp_index {
        return false;
    }
    ctx.output.pop();
    if let Some(temp_value) = set_temp
        .base()
        .value
        .map(crate::graph::item_arena::clone_id)
    {
        get_prop.object = crate::graph::item_arena::alloc_current(temp_value);
    }
    let (src, line) = typed_src_line(value);
    if is_increment {
        ctx.stack.add_to_output(Box::new(PostIncrementAvm2Item::new(
            src,
            line,
            crate::graph::item_arena::alloc_current(Box::new(get_prop)),
            Some(crate::graph::item_arena::alloc_current(Box::new(
                TypeItem::number(),
            ))),
        )));
    } else {
        ctx.stack.add_to_output(Box::new(PostDecrementAvm2Item::new(
            src,
            line,
            crate::graph::item_arena::alloc_current(Box::new(get_prop)),
            Some(crate::graph::item_arena::alloc_current(Box::new(
                TypeItem::number(),
            ))),
        )));
    }
    true
}
