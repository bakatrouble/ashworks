// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.action.model.SetTypeActionItem`:
//! assignment-target interface for the set items
//! (Java interface; the port's
//! `is_set_type_action_item` registry enumerates the
//! concrete items).
//!
//! Documented deviations: Java returns live references
//! (and `null` compound values); the port returns
//! clones for `getObject`/`getValue` (constructed
//! items have no stored reference to give) and
//! `Option` views for the compound accessors.

use crate::graph::graph_target_item::GraphTargetItem;

/// Set-type assignment interface (Java
/// `SetTypeActionItem`).
pub trait SetTypeActionItem: GraphTargetItem {
    /// Gets object (Java `getObject`: the get-form of
    /// this assignment target).
    fn get_object(&self) -> crate::graph::item_arena::ItemId;

    /// Gets value (Java `getValue`).
    fn get_value(&self) -> crate::graph::item_arena::ItemId;

    /// Sets temp register (Java `setTempRegister`).
    fn set_temp_register(&mut self, reg_index: i32);

    /// Gets temp register (Java `getTempRegister`).
    fn get_temp_register(&self) -> i32;

    /// Sets value (Java `setValue`; the post-increment
    /// items throw `UnsupportedOperationException`
    /// upstream, ported as a panic there).
    fn set_value(&mut self, value: crate::graph::item_arena::ItemId);

    /// Gets compound value (Java `getCompoundValue`).
    fn get_compound_value(&self) -> Option<crate::graph::item_arena::ItemRc>;

    /// Sets compound value (Java `setCompoundValue`).
    fn set_compound_value(&mut self, value: Option<crate::graph::item_arena::ItemId>);

    /// Sets compound operator (Java
    /// `setCompoundOperator`).
    fn set_compound_operator(&mut self, operator: Option<String>);

    /// Gets compound operator (Java
    /// `getCompoundOperator`).
    fn get_compound_operator(&self) -> Option<&str>;
}

/// `getValue` dispatch over the concrete set-type
/// items (Java interface call; the port matches
/// concrete types as elsewhere).
#[must_use]
pub fn set_type_get_value(
    item_id: crate::graph::item_arena::ItemId,
) -> Option<crate::graph::item_arena::ItemId> {
    crate::graph::item_arena::with_item(item_id, |item| set_type_get_value_inner(item)).flatten()
}

fn set_type_get_value_inner<T: GraphTargetItem + ?Sized>(
    item: &T,
) -> Option<crate::graph::item_arena::ItemId> {
    use super::define_local_action_item::DefineLocalActionItem;
    use super::post_increment_action_item::PostDecrementActionItem;
    use super::post_increment_action_item::PostIncrementActionItem;
    use super::set_member_action_item::SetMemberActionItem;
    use super::set_property_action_item::SetPropertyActionItem;
    use super::set_variable_action_item::SetVariableActionItem;
    use super::store_register_action_item::StoreRegisterActionItem;
    macro_rules! try_get {
        ($t:ty) => {
            if let Some(value) = item.as_any().downcast_ref::<$t>() {
                return Some(value.get_value());
            }
        };
    }
    try_get!(StoreRegisterActionItem);
    try_get!(SetVariableActionItem);
    try_get!(SetMemberActionItem);
    try_get!(SetPropertyActionItem);
    try_get!(DefineLocalActionItem);
    try_get!(PostIncrementActionItem);
    try_get!(PostDecrementActionItem);
    None
}

/// `getObject` dispatch over the concrete set-type
/// items (Java interface call).
#[must_use]
pub fn set_type_get_object(
    item_id: crate::graph::item_arena::ItemId,
) -> Option<crate::graph::item_arena::ItemId> {
    crate::graph::item_arena::with_item(item_id, |item| set_type_get_object_inner(item)).flatten()
}

fn set_type_get_object_inner<T: GraphTargetItem + ?Sized>(
    item: &T,
) -> Option<crate::graph::item_arena::ItemId> {
    use super::define_local_action_item::DefineLocalActionItem;
    use super::post_increment_action_item::PostDecrementActionItem;
    use super::post_increment_action_item::PostIncrementActionItem;
    use super::set_member_action_item::SetMemberActionItem;
    use super::set_property_action_item::SetPropertyActionItem;
    use super::set_variable_action_item::SetVariableActionItem;
    use super::store_register_action_item::StoreRegisterActionItem;
    macro_rules! try_get {
        ($t:ty) => {
            if let Some(value) = item.as_any().downcast_ref::<$t>() {
                return Some(value.get_object());
            }
        };
    }
    try_get!(StoreRegisterActionItem);
    try_get!(SetVariableActionItem);
    try_get!(SetMemberActionItem);
    try_get!(SetPropertyActionItem);
    try_get!(DefineLocalActionItem);
    try_get!(PostIncrementActionItem);
    try_get!(PostDecrementActionItem);
    None
}

/// `getCompoundOperator` dispatch (owned, Java
/// `getCompoundOperator`).
#[must_use]
pub fn set_type_compound_operator(item_id: crate::graph::item_arena::ItemId) -> Option<String> {
    crate::graph::item_arena::with_item(item_id, |item| set_type_compound_operator_inner(item))
        .flatten()
}

fn set_type_compound_operator_inner<T: GraphTargetItem + ?Sized>(item: &T) -> Option<String> {
    use super::define_local_action_item::DefineLocalActionItem;
    use super::post_increment_action_item::PostDecrementActionItem;
    use super::post_increment_action_item::PostIncrementActionItem;
    use super::set_member_action_item::SetMemberActionItem;
    use super::set_property_action_item::SetPropertyActionItem;
    use super::set_variable_action_item::SetVariableActionItem;
    use super::store_register_action_item::StoreRegisterActionItem;
    macro_rules! try_get {
        ($t:ty) => {
            if let Some(value) = item.as_any().downcast_ref::<$t>() {
                return value.get_compound_operator().map(str::to_string);
            }
        };
    }
    try_get!(StoreRegisterActionItem);
    try_get!(SetVariableActionItem);
    try_get!(SetMemberActionItem);
    try_get!(SetPropertyActionItem);
    try_get!(DefineLocalActionItem);
    try_get!(PostIncrementActionItem);
    try_get!(PostDecrementActionItem);
    None
}

/// `setValue` dispatch over the concrete set-type
/// items; returns false when the item is not one
/// (Java interface call; post-increment forms
/// panic upstream, preserved there).
#[must_use]
pub fn set_type_set_value(
    item_id: crate::graph::item_arena::ItemId,
    value: crate::graph::item_arena::ItemId,
) -> bool {
    crate::graph::item_arena::with_item_mut(item_id, |item| set_type_set_value_inner(item, value))
        .unwrap_or_default()
}

fn set_type_set_value_inner<T: GraphTargetItem + ?Sized>(
    item: &mut T,
    value: crate::graph::item_arena::ItemId,
) -> bool {
    use super::define_local_action_item::DefineLocalActionItem;
    use super::post_increment_action_item::PostDecrementActionItem;
    use super::post_increment_action_item::PostIncrementActionItem;
    use super::set_member_action_item::SetMemberActionItem;
    use super::set_property_action_item::SetPropertyActionItem;
    use super::set_variable_action_item::SetVariableActionItem;
    use super::store_register_action_item::StoreRegisterActionItem;
    macro_rules! try_set {
        ($t:ty) => {
            if let Some(value_item) = item.as_any_mut().downcast_mut::<$t>() {
                value_item.set_value(value);
                return true;
            }
        };
    }
    try_set!(StoreRegisterActionItem);
    try_set!(SetVariableActionItem);
    try_set!(SetMemberActionItem);
    try_set!(SetPropertyActionItem);
    try_set!(DefineLocalActionItem);
    try_set!(PostIncrementActionItem);
    try_set!(PostDecrementActionItem);
    false
}
