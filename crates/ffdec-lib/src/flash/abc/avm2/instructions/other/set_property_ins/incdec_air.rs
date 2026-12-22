// SPDX-License-Identifier: LGPL-3.0-or-later
//! TestIncDec9/10 AIR segments of `handleSetProperty`,
//! split from `handle` for the line gate (same
//! deviations documented there).

use crate::flash::abc::avm2::instructions::ins_behavior::InsTranslateCtx;
use crate::flash::abc::avm2::model::convert_avm2_item::ConvertAvm2Item;
use crate::flash::abc::avm2::model::full_multiname_avm2_item::FullMultinameAvm2Item;
use crate::flash::abc::avm2::model::get_lex_avm2_item::GetLexAvm2Item;
use crate::flash::abc::avm2::model::get_property_avm2_item::GetPropertyAvm2Item;
use crate::flash::abc::avm2::model::operations::pre_decrement_avm2_item::PreDecrementAvm2Item;
use crate::flash::abc::avm2::model::operations::pre_increment_avm2_item::PreIncrementAvm2Item;
use crate::flash::abc::avm2::model::post_decrement_avm2_item::PostDecrementAvm2Item;
use crate::flash::abc::avm2::model::post_increment_avm2_item::PostIncrementAvm2Item;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::duplicate_item::DuplicateItem;
use crate::graph::model::duplicate_source_item::DuplicateSourceItem;
use crate::graph::model::push_item::PushItem;
use crate::graph::model::set_temporary_item::SetTemporaryItem;
use crate::graph::type_item::TypeItem;

use super::handle::{inc_dec, output_tail_set_temp, typed_src_line};

fn lex_matches(ctx: &InsTranslateCtx, multiname_index: i32, get_lex: &GetLexAvm2Item) -> bool {
    // Java: constants.getMultiname(idx).equals(
    // getLex.propertyName) -- ported as index equality
    // (documented proxy).
    let _ = ctx;
    get_lex.multiname_index == multiname_index
}

/// TestIncDec9 with result AIR.
pub(super) fn seg_9_with_result(
    ctx: &mut InsTranslateCtx,
    value: crate::graph::item_arena::ItemId,
    multiname: &FullMultinameAvm2Item,
    multiname_index: i32,
) -> bool {
    let value_rc = crate::graph::unit_arena::must_rc(value);
    let Some(dup) = value_rc.as_any().downcast_ref::<DuplicateItem>() else {
        return false;
    };
    let peeked = ctx.stack.peek_rc();
    let Some(peek_ds) = peeked
        .as_ref()
        .and_then(|peek| peek.as_any().downcast_ref::<DuplicateSourceItem>())
    else {
        return false;
    };
    if dup.temp_index != peek_ds.temp_index {
        return false;
    }
    let Some(set_temp) = output_tail_set_temp(ctx) else {
        return false;
    };
    if set_temp.temp_index != dup.temp_index {
        return false;
    }
    let Some(set_value) = set_temp.base().value else {
        return false;
    };
    let Some((is_increment, operand)) = inc_dec(set_value) else {
        return false;
    };
    let operand_rc = crate::graph::unit_arena::must_rc(operand);
    let ok = if let Some(get_lex) = operand_rc.as_any().downcast_ref::<GetLexAvm2Item>() {
        lex_matches(ctx, multiname_index, get_lex)
    } else if let Some(get_prop) = operand_rc.as_any().downcast_ref::<GetPropertyAvm2Item>() {
        crate::graph::unit_arena::must_rc(get_prop.property_name)
            .as_any()
            .downcast_ref::<FullMultinameAvm2Item>()
            .is_some_and(|fm| fm.compare_same(multiname))
    } else {
        false
    };
    if !ok {
        return false;
    }
    ctx.output.pop();
    ctx.stack.pop();
    ctx.stack.move_to_stack(ctx.output);
    let (src, line) = typed_src_line(set_value);
    if is_increment {
        ctx.stack
            .push(crate::graph::item_arena::alloc_current(Box::new(
                PreIncrementAvm2Item::new(
                    src,
                    line,
                    operand,
                    Some(crate::graph::item_arena::alloc_current(Box::new(
                        TypeItem::number(),
                    ))),
                ),
            )));
    } else {
        ctx.stack
            .push(crate::graph::item_arena::alloc_current(Box::new(
                PreDecrementAvm2Item::new(
                    src,
                    line,
                    operand,
                    Some(crate::graph::item_arena::alloc_current(Box::new(
                        TypeItem::number(),
                    ))),
                ),
            )));
    }
    true
}

/// TestIncDec9 no result AIR.
pub(super) fn seg_9_no_result(
    ctx: &mut InsTranslateCtx,
    value: crate::graph::item_arena::ItemId,
    multiname: &FullMultinameAvm2Item,
) -> bool {
    let Some((is_increment, inner)) = inc_dec(value) else {
        return false;
    };
    let inner_rc = crate::graph::unit_arena::must_rc(inner);
    let Some(get_prop) = inner_rc.as_any().downcast_ref::<GetPropertyAvm2Item>().map(
        crate::flash::abc::avm2::model::get_property_avm2_item::GetPropertyAvm2Item::arena_copy,
    ) else {
        return false;
    };
    let fm_rc = crate::graph::unit_arena::must_rc(get_prop.property_name);
    let Some(fm) = fm_rc.as_any().downcast_ref::<FullMultinameAvm2Item>() else {
        return false;
    };
    if !fm.compare_same(multiname) {
        return false;
    }
    let (src, line) = typed_src_line(value);
    if is_increment {
        ctx.stack
            .add_to_output(crate::graph::item_arena::alloc_current(Box::new(
                PreIncrementAvm2Item::new(
                    src,
                    line,
                    crate::graph::item_arena::alloc_current(Box::new(get_prop)),
                    Some(crate::graph::item_arena::alloc_current(Box::new(
                        TypeItem::number(),
                    ))),
                ),
            )));
    } else {
        ctx.stack
            .add_to_output(crate::graph::item_arena::alloc_current(Box::new(
                PreDecrementAvm2Item::new(
                    src,
                    line,
                    crate::graph::item_arena::alloc_current(Box::new(get_prop)),
                    Some(crate::graph::item_arena::alloc_current(Box::new(
                        TypeItem::number(),
                    ))),
                ),
            )));
    }
    true
}

/// TestInc10 with result AIR.
#[expect(
    clippy::too_many_lines,
    reason = "faithful port of the Java AIR segment"
)]
pub(super) fn seg_10_with_result_air(
    ctx: &mut InsTranslateCtx,
    value: crate::graph::item_arena::ItemId,
    multiname: &FullMultinameAvm2Item,
    multiname_index: i32,
) -> bool {
    let Some((is_increment, inner)) = inc_dec(value) else {
        return false;
    };
    let inner_rc = crate::graph::unit_arena::must_rc(inner);
    let Some(dup) = inner_rc.as_any().downcast_ref::<DuplicateItem>() else {
        return false;
    };
    if ctx.output.len() < 2 {
        return false;
    }
    let tail = ctx.output.len() - 1;
    let Some(ds_temp) = ctx
        .output
        .get(tail)
        .and_then(|id| {
            crate::graph::item_arena::with_item(*id, |item| {
                item.as_any()
                    .downcast_ref::<PushItem>()
                    .and_then(|push| push.base().value)
            })
            .flatten()
        })
        .and_then(|value_id| {
            crate::graph::unit_arena::must_rc(value_id)
                .as_any()
                .downcast_ref::<DuplicateSourceItem>()
                .map(|ds| ds.temp_index)
        })
    else {
        return false;
    };
    if ds_temp != dup.temp_index {
        return false;
    }
    let Some(set_temp) = ({
        {
            {
                ctx.output.get(tail - 1).and_then(|id| {
                    crate::graph::item_arena::current_arena().and_then(|arena| {
                        arena
                            .borrow()
                            .get(*id)
                            .as_any()
                            .downcast_ref::<SetTemporaryItem>()
                            .map(crate::graph::model::set_temporary_item::SetTemporaryItem::arena_copy)
                    })
                })
            }
        }
    }) else {
        return false;
    };
    if set_temp.temp_index != dup.temp_index {
        return false;
    }
    let Some(set_value) = set_temp.base().value else {
        return false;
    };
    let set_value_rc = crate::graph::unit_arena::must_rc(set_value);
    let Some(convert) = set_value_rc.as_any().downcast_ref::<ConvertAvm2Item>() else {
        return false;
    };
    let Some(operand) = convert.base().value else {
        return false;
    };
    let operand_rc = crate::graph::unit_arena::must_rc(operand);
    let ok = if let Some(get_lex) = operand_rc.as_any().downcast_ref::<GetLexAvm2Item>() {
        lex_matches(ctx, multiname_index, get_lex)
    } else if let Some(get_prop) = operand_rc.as_any().downcast_ref::<GetPropertyAvm2Item>() {
        crate::graph::unit_arena::must_rc(get_prop.property_name)
            .as_any()
            .downcast_ref::<FullMultinameAvm2Item>()
            .is_some_and(|fm| fm.compare_same(multiname))
    } else {
        false
    };
    if !ok {
        return false;
    }
    ctx.output.pop();
    ctx.output.pop();
    ctx.stack.move_to_stack(ctx.output);
    let (src, line) = typed_src_line(value);
    if is_increment {
        ctx.stack
            .push(crate::graph::item_arena::alloc_current(Box::new(
                PostIncrementAvm2Item::new(
                    src,
                    line,
                    operand,
                    Some(crate::graph::item_arena::alloc_current(Box::new(
                        TypeItem::number(),
                    ))),
                ),
            )));
    } else {
        ctx.stack
            .push(crate::graph::item_arena::alloc_current(Box::new(
                PostDecrementAvm2Item::new(
                    src,
                    line,
                    operand,
                    Some(crate::graph::item_arena::alloc_current(Box::new(
                        TypeItem::number(),
                    ))),
                ),
            )));
    }
    true
}

/// TestInc10 no result AIR.
#[expect(
    clippy::similar_names,
    reason = "inner/inner2 ids and their slot handles kept parallel"
)]
pub(super) fn seg_10_no_result_air(
    ctx: &mut InsTranslateCtx,
    value: crate::graph::item_arena::ItemId,
    multiname: &FullMultinameAvm2Item,
) -> bool {
    let Some((is_increment, inner)) = inc_dec(value) else {
        return false;
    };
    let inner_rc = crate::graph::unit_arena::must_rc(inner);
    let Some(convert) = inner_rc.as_any().downcast_ref::<ConvertAvm2Item>() else {
        return false;
    };
    let Some(inner2) = convert.base().value else {
        return false;
    };
    let inner2_rc = crate::graph::unit_arena::must_rc(inner2);
    let Some(get_prop) = inner2_rc
        .as_any()
        .downcast_ref::<GetPropertyAvm2Item>()
        .map(
            crate::flash::abc::avm2::model::get_property_avm2_item::GetPropertyAvm2Item::arena_copy,
        )
    else {
        return false;
    };
    let fm_rc = crate::graph::unit_arena::must_rc(get_prop.property_name);
    let Some(fm) = fm_rc.as_any().downcast_ref::<FullMultinameAvm2Item>() else {
        return false;
    };
    if !fm.compare_same(multiname) {
        return false;
    }
    let (src, line) = typed_src_line(value);
    if is_increment {
        ctx.stack
            .add_to_output(crate::graph::item_arena::alloc_current(Box::new(
                PostIncrementAvm2Item::new(
                    src,
                    line,
                    crate::graph::item_arena::alloc_current(Box::new(get_prop)),
                    Some(crate::graph::item_arena::alloc_current(Box::new(
                        TypeItem::number(),
                    ))),
                ),
            )));
    } else {
        ctx.stack
            .add_to_output(crate::graph::item_arena::alloc_current(Box::new(
                PostDecrementAvm2Item::new(
                    src,
                    line,
                    crate::graph::item_arena::alloc_current(Box::new(get_prop)),
                    Some(crate::graph::item_arena::alloc_current(Box::new(
                        TypeItem::number(),
                    ))),
                ),
            )));
    }
    true
}
