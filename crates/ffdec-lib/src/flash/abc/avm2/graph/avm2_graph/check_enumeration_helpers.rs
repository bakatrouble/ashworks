// SPDX-License-Identifier: LGPL-3.0-or-later
//! Helpers for `AVM2Graph.checkEnumerationLoop`
//! (layout split): next-item matching, the mutable
//! deep search marking `localReg`, side-specific
//! usage removal, and `SetType` value/object access.

use crate::flash::abc::avm2::model::has_next_avm2_item::HasNextAvm2Item;
use crate::flash::abc::avm2::model::init_property_avm2_item::InitPropertyAvm2Item;
use crate::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
use crate::flash::abc::avm2::model::next_name_avm2_item::NextNameAvm2Item;
use crate::flash::abc::avm2::model::next_value_avm2_item::NextValueAvm2Item;
use crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
use crate::flash::abc::avm2::model::set_property_avm2_item::SetPropertyAvm2Item;
use crate::flash::abc::avm2::model::set_slot_avm2_item::SetSlotAvm2Item;
use crate::flash::abc::avm2::model::set_super_avm2_item::SetSuperAvm2Item;
use crate::graph::graph_target_item::{GraphTargetItem, objects_value_equals};
use crate::graph::model::comma_expression_item::CommaExpressionItem;
use crate::graph::model::if_item::IfItem;

use super::Avm2Graph;

/// Next-value/next-name match result (Java
/// `kindRef`: 1 = value, 2 = name).
pub(super) enum NextKind {
    Value,
    Name,
}

/// Which side of a next item's usage to remove
/// (Java removes only the scanned side: obj usages
/// in the obj scan, index usages in the index scan).
#[derive(Clone, Copy)]
pub(super) enum NextUsageSide {
    Obj,
    Index,
}

pub(super) fn next_obj_index(
    item: &dyn GraphTargetItem,
) -> Option<(NextKind, &dyn GraphTargetItem, &dyn GraphTargetItem)> {
    if let Some(next_value) = item.as_any().downcast_ref::<NextValueAvm2Item>() {
        Some((
            NextKind::Value,
            next_value.obj.as_ref(),
            next_value.index.as_ref(),
        ))
    } else if let Some(next_name) = item.as_any().downcast_ref::<NextNameAvm2Item>() {
        Some((
            NextKind::Name,
            next_name.obj.as_ref(),
            next_name.index.as_ref(),
        ))
    } else {
        None
    }
}

/// Mutable deep search assigning `localReg` on the
/// first matching next item (Java visitor branch).
/// Returns the kind when handled.
#[allow(
    clippy::expect_used,
    reason = "block subs were just checked with is_block_item in the same branch"
)]
pub(super) fn find_and_mark_next(
    item: &mut Box<dyn GraphTargetItem>,
    hn: &HasNextAvm2Item,
) -> Option<NextKind> {
    if let Some(next_value) = item.as_any_mut().downcast_mut::<NextValueAvm2Item>() {
        if objects_value_equals(next_value.obj.as_ref(), hn.obj.as_deref()?)
            && objects_value_equals(next_value.index.as_ref(), hn.index.as_deref()?)
        {
            next_value.local_reg = hn.index.as_ref().map(|index| index.clone_box());
            return Some(NextKind::Value);
        }
        return None;
    }
    if let Some(next_name) = item.as_any_mut().downcast_mut::<NextNameAvm2Item>() {
        if objects_value_equals(next_name.obj.as_ref(), hn.obj.as_deref()?)
            && objects_value_equals(next_name.index.as_ref(), hn.index.as_deref()?)
        {
            next_name.local_reg = hn.index.as_ref().map(|index| index.clone_box());
            return Some(NextKind::Name);
        }
        return None;
    }
    if let Some(comma) = item.as_any_mut().downcast_mut::<CommaExpressionItem>() {
        for command in &mut comma.commands {
            if let Some(kind) = find_and_mark_next(command, hn) {
                return Some(kind);
            }
        }
        return None;
    }
    if let Some(if_item) = item.as_any_mut().downcast_mut::<IfItem>() {
        if let Some(kind) = find_and_mark_next(&mut if_item.expression, hn) {
            return Some(kind);
        }
        for branch in if_item
            .on_true
            .iter_mut()
            .chain(if_item.on_false.iter_mut())
        {
            if let Some(kind) = find_and_mark_next(branch, hn) {
                return Some(kind);
            }
        }
        return None;
    }
    if let Some(set_local) = item.as_any_mut().downcast_mut::<SetLocalAvm2Item>() {
        if set_local.base_mut().value.is_some() {
            // Crawl into the wrapped value (FLEX-250 Rc sharing:
            // clone out, recurse, write back).
            let mut boxed = set_local
                .base_mut()
                .value
                .take()
                .map(|rc| rc.clone_box())
                .expect("value checked above");
            let found = find_and_mark_next(&mut boxed, hn);
            set_local.base_mut().value = Some(std::rc::Rc::from(boxed));
            return found;
        }
        return None;
    }
    if crate::graph::block::is_block_item(item.as_ref()) {
        let subs_len =
            crate::graph::block::block_subs_ref(item.as_ref()).map_or(0, |subs| subs.len());
        for sub_index in 0..subs_len {
            let mut subs = crate::graph::block::block_subs_mut(item).expect("block subs");
            for sub_item in subs[sub_index].iter_mut() {
                if let Some(kind) = find_and_mark_next(sub_item, hn) {
                    return Some(kind);
                }
            }
        }
    }
    None
}

/// Removes the next item's usage of `reg_index` from
/// `usages`, for the scanned side only (Java removes
/// obj usage in the obj scan and index usage in the
/// index scan).
pub(super) fn remove_next_usage(
    gti: &dyn GraphTargetItem,
    reg_index: i32,
    usages: &mut crate::graph::fast_hasher::FastHashSet<i32>,
    owner: &Avm2Graph,
    side: NextUsageSide,
) {
    let remove_local =
        |item: &dyn GraphTargetItem, usages: &mut crate::graph::fast_hasher::FastHashSet<i32>| {
            if let Some(local) = item.as_any().downcast_ref::<LocalRegAvm2Item>()
                && local.reg_index == reg_index
            {
                let ip = local.base().src.as_ref().map_or(-1, |src| {
                    owner.code.borrow().adr2pos(src.get_address()).unwrap_or(-1)
                });
                usages.remove(&ip);
            }
        };
    if let Some(next_value) = gti.as_any().downcast_ref::<NextValueAvm2Item>() {
        match side {
            NextUsageSide::Obj => remove_local(next_value.obj.as_ref(), usages),
            NextUsageSide::Index => remove_local(next_value.index.as_ref(), usages),
        }
    }
    if let Some(next_name) = gti.as_any().downcast_ref::<NextNameAvm2Item>() {
        match side {
            NextUsageSide::Obj => remove_local(next_name.obj.as_ref(), usages),
            NextUsageSide::Index => remove_local(next_name.index.as_ref(), usages),
        }
    }
}

pub(super) fn set_type_value(item: &dyn GraphTargetItem) -> Option<&dyn GraphTargetItem> {
    let any = item.as_any();
    if let Some(set_local) = any.downcast_ref::<SetLocalAvm2Item>() {
        set_local.get_value()
    } else if let Some(set_property) = any.downcast_ref::<SetPropertyAvm2Item>() {
        set_property.get_value()
    } else if let Some(set_slot) = any.downcast_ref::<SetSlotAvm2Item>() {
        set_slot.get_value()
    } else if let Some(set_super) = any.downcast_ref::<SetSuperAvm2Item>() {
        set_super.get_value()
    } else if let Some(init_property) = any.downcast_ref::<InitPropertyAvm2Item>() {
        init_property.get_value()
    } else {
        None
    }
}

pub(super) fn set_type_object(item: &dyn GraphTargetItem) -> Box<dyn GraphTargetItem> {
    let any = item.as_any();
    if let Some(set_local) = any.downcast_ref::<SetLocalAvm2Item>() {
        return set_local.get_object();
    }
    if let Some(set_property) = any.downcast_ref::<SetPropertyAvm2Item>() {
        return set_property.get_object();
    }
    Box::new(crate::graph::model::any_item::AnyItem::new())
}
