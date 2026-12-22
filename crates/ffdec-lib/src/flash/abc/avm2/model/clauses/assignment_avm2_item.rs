// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.clauses.AssignmentAVM2Item`
//! (Java interface; ported as a trait. Java
//! `returnType()` is the `GraphTargetItem` method, so the
//! trait only adds `getObject` — returning a boxed
//! object as in the port's set items; the
//! pre/post-increment items' inherent `get_object`
//! keeps returning their object field by reference.)

use crate::graph::graph_target_item::GraphTargetItem;

/// Assignment interface (Java `AssignmentAVM2Item`).
pub trait AssignmentAvm2Item: GraphTargetItem {
    /// Gets object (Java `getObject`).
    fn get_object(&self) -> crate::graph::item_arena::ItemId;
}

/// Whether `item` is an assignment item (Java
/// `instanceof AssignmentAVM2Item`).
#[must_use]
pub fn is_assignment_item(item_id: crate::graph::item_arena::ItemId) -> bool {
    crate::graph::item_arena::with_item(item_id, |item| is_assignment_item_inner(item))
        .unwrap_or_default()
}

fn is_assignment_item_inner<T: GraphTargetItem + ?Sized>(item: &T) -> bool {
    use crate::flash::abc::avm2::model::operations::pre_decrement_avm2_item::PreDecrementAvm2Item;
    use crate::flash::abc::avm2::model::operations::pre_increment_avm2_item::PreIncrementAvm2Item;

    let any = item.as_any();
    any.downcast_ref::<crate::flash::abc::avm2::model::init_property_avm2_item::InitPropertyAvm2Item>()
        .is_some()
        || any
            .downcast_ref::<crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item>()
            .is_some()
        || any
            .downcast_ref::<crate::flash::abc::avm2::model::set_property_avm2_item::SetPropertyAvm2Item>()
            .is_some()
        || any
            .downcast_ref::<crate::flash::abc::avm2::model::set_slot_avm2_item::SetSlotAvm2Item>()
            .is_some()
        || any
            .downcast_ref::<crate::flash::abc::avm2::model::set_super_avm2_item::SetSuperAvm2Item>()
            .is_some()
        || any
            .downcast_ref::<crate::flash::abc::avm2::model::post_increment_avm2_item::PostIncrementAvm2Item>()
            .is_some()
        || any
            .downcast_ref::<crate::flash::abc::avm2::model::post_decrement_avm2_item::PostDecrementAvm2Item>()
            .is_some()
        || any.downcast_ref::<PreIncrementAvm2Item>().is_some()
        || any.downcast_ref::<PreDecrementAvm2Item>().is_some()
}
