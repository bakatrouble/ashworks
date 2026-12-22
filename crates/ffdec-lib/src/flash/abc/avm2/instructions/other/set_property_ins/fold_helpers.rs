// SPDX-License-Identifier: LGPL-3.0-or-later
//! Shared helpers for the `foldPrefixPropertyUpdate` /
//! `foldPostfixPropertyUpdate` folds (split from
//! `folds` for the layout limit).

use crate::flash::abc::avm2::instructions::ins_behavior::InsTranslateCtx;
use crate::flash::abc::avm2::model::decrement_avm2_item::DecrementAvm2Item;
use crate::flash::abc::avm2::model::increment_avm2_item::IncrementAvm2Item;
use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::type_item::TypeItem;

use super::super::super::localregs::get_local_type_ins::fold_unsigned::usages_of;

pub(super) fn boxes_type_eq(
    left: crate::graph::item_arena::ItemId,
    right: crate::graph::item_arena::ItemId,
) -> bool {
    crate::graph::item_arena::with_item(left, |left| {
        crate::graph::item_arena::with_item(right, |right| {
            match (
                left.as_any().downcast_ref::<TypeItem>(),
                right.as_any().downcast_ref::<TypeItem>(),
            ) {
                (Some(left), Some(right)) => left.type_eq(right),
                _ => false,
            }
        })
        .unwrap_or_default()
    })
    .unwrap_or_default()
}

pub(super) fn type_is(item: crate::graph::item_arena::ItemId, expected: &TypeItem) -> bool {
    crate::graph::item_arena::with_item(item, |item| {
        item.as_any()
            .downcast_ref::<TypeItem>()
            .is_some_and(|ty| ty.type_eq(expected))
    })
    .unwrap_or_default()
}

pub(super) fn inc_dec_inner(
    item: crate::graph::item_arena::ItemId,
) -> Option<(bool, crate::graph::item_arena::ItemId)> {
    crate::graph::item_arena::with_item(item, |item| {
        if let Some(inc) = item.as_any().downcast_ref::<IncrementAvm2Item>() {
            return inc.base().value.map(|value| (true, value));
        }
        if let Some(dec) = item.as_any().downcast_ref::<DecrementAvm2Item>() {
            return dec.base().value.map(|value| (false, value));
        }
        None
    })
    .flatten()
}

pub(super) fn usages_contain_single(
    ctx: &InsTranslateCtx,
    saved_src: &std::rc::Rc<
        crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction,
    >,
    loaded_src: &std::rc::Rc<
        crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction,
    >,
) -> bool {
    let Some(code) = ctx.code.clone() else {
        return false;
    };
    let (Ok(saved_ip), Ok(loaded_ip)) = (
        code.adr2pos(saved_src.get_address()),
        code.adr2pos(loaded_src.get_address()),
    ) else {
        return false;
    };
    let usages = usages_of(ctx, saved_ip);
    usages.len() == 1 && usages.contains(&loaded_ip)
}
