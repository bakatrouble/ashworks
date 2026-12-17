// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.action.model.SetTypeActionItem`:
//! assignment-target interface for the post-increment/
//! decrement items (Java interface; the port's
//! `is_set_type_action_item` registry enumerates the
//! concrete items in `post_increment_action_items`).

use crate::graph::graph_target_item::GraphTargetItem;

/// Set-type assignment interface (Java
/// `SetTypeActionItem`).
pub trait SetTypeActionItem: GraphTargetItem {
    /// Gets object (Java `getObject`).
    fn get_object(&self) -> &dyn GraphTargetItem;

    /// Gets value (Java `getValue`).
    fn get_value(&self) -> Box<dyn GraphTargetItem>;

    /// Sets temp register (Java `setTempRegister`).
    fn set_temp_register(&mut self, reg_index: i32);

    /// Gets temp register (Java `getTempRegister`).
    fn get_temp_register(&self) -> i32;

    /// Sets value (Java `setValue`; the ported items
    /// throw `UnsupportedOperationException` upstream,
    /// ported as a panic).
    fn set_value(&mut self, value: Box<dyn GraphTargetItem>);

    /// Gets compound value (Java `getCompoundValue`;
    /// unsupported upstream, ported as a panic).
    fn get_compound_value(&self) -> Box<dyn GraphTargetItem>;

    /// Sets compound value (Java `setCompoundValue`;
    /// unsupported upstream, ported as a panic).
    fn set_compound_value(&mut self, value: Box<dyn GraphTargetItem>);

    /// Sets compound operator (Java
    /// `setCompoundOperator`; unsupported upstream,
    /// ported as a panic).
    fn set_compound_operator(&mut self, operator: &str);

    /// Gets compound operator (Java
    /// `getCompoundOperator`; unsupported upstream,
    /// ported as a panic).
    fn get_compound_operator(&self) -> String;
}
