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
    fn get_object(&self) -> Box<dyn GraphTargetItem>;

    /// Gets value (Java `getValue`).
    fn get_value(&self) -> Box<dyn GraphTargetItem>;

    /// Sets temp register (Java `setTempRegister`).
    fn set_temp_register(&mut self, reg_index: i32);

    /// Gets temp register (Java `getTempRegister`).
    fn get_temp_register(&self) -> i32;

    /// Sets value (Java `setValue`; the post-increment
    /// items throw `UnsupportedOperationException`
    /// upstream, ported as a panic there).
    fn set_value(&mut self, value: Box<dyn GraphTargetItem>);

    /// Gets compound value (Java `getCompoundValue`).
    fn get_compound_value(&self) -> Option<&dyn GraphTargetItem>;

    /// Sets compound value (Java `setCompoundValue`).
    fn set_compound_value(&mut self, value: Option<Box<dyn GraphTargetItem>>);

    /// Sets compound operator (Java
    /// `setCompoundOperator`).
    fn set_compound_operator(&mut self, operator: Option<String>);

    /// Gets compound operator (Java
    /// `getCompoundOperator`).
    fn get_compound_operator(&self) -> Option<&str>;
}
