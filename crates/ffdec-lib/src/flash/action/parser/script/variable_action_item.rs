// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `flash/action/parser/script/VariableActionItem.java`:
//! a variable reference wrapper whose boxed value is
//! resolved later by the parser (and consulted by the
//! class detector / member scope).
//!
//! Documented deviations:
//! - The boxed value field is `Box<dyn GraphTargetItem>`
//!   (Java `ActionItem` interface field; all ported
//!   `ActionItem`s are `GraphTargetItem`s).
//! - `toSource`/`toSourceIgnoreReturnValue` are deferred
//!   with the source-generator port (the item contributes
//!   nothing until boxed, as upstream).

use std::any::Any;

use crate::flash::action::model::action_item::{ActionItem, ActionItemBase};
use crate::flash::action::model::get_member_action_item::GetMemberActionItem;
use crate::flash::action::model::set_member_action_item::SetMemberActionItem;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::graph_target_item::target_base::TargetBase;
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

/// Variable action item (Java `VariableActionItem`).
pub struct VariableActionItem {
    action_item: ActionItemBase,
    boxed_value: Option<crate::graph::item_arena::ItemId>,
    variable_name: String,
    store_value: Option<crate::graph::item_arena::ItemId>,
    definition: bool,
    resolved_member: Option<Box<GetMemberActionItem>>,
    position: i32,
}

impl VariableActionItem {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            action_item: self.action_item.clone(),
            boxed_value: self.boxed_value.map(|id| arena.copy_subtree(id)),
            variable_name: self.variable_name.clone(),
            store_value: self.store_value.map(|id| arena.copy_subtree(id)),
            definition: self.definition,
            resolved_member: self
                .resolved_member
                .as_ref()
                .map(|v| Box::new(v.arena_copy_mapped(arena))),
            position: self.position,
        }
    }
}

impl VariableActionItem {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            action_item: self.action_item.clone(),
            boxed_value: self.boxed_value,
            variable_name: self.variable_name.clone(),
            store_value: self.store_value,
            definition: self.definition,
            resolved_member: self
                .resolved_member
                .as_ref()
                .map(|v| Box::new(v.arena_copy())),
            position: self.position,
        }
    }
}

impl std::fmt::Debug for VariableActionItem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VariableActionItem")
            .field("variable_name", &self.variable_name)
            .field("definition", &self.definition)
            .field("position", &self.position)
            .field("has_boxed", &self.boxed_value.is_some())
            .field("has_store", &self.store_value.is_some())
            .finish_non_exhaustive()
    }
}

impl VariableActionItem {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        variable_name: &str,
        store_value: Option<crate::graph::item_arena::ItemId>,
        definition: bool,
    ) -> Self {
        Self {
            action_item: ActionItemBase::new(),
            boxed_value: None,
            variable_name: variable_name.to_string(),
            store_value,
            definition,
            resolved_member: None,
            position: -1,
        }
    }

    /// Sets the resolved member (Java `setResolvedMember`).
    pub fn set_resolved_member(&mut self, resolved_member: GetMemberActionItem) {
        self.resolved_member = Some(Box::new(resolved_member));
    }

    /// Boxes the resolved member (Java
    /// `boxResolvedMember`); false when unresolved.
    pub fn box_resolved_member(&mut self) -> bool {
        let Some(resolved) = self.resolved_member.as_ref().map(|v| v.arena_copy()) else {
            return false;
        };
        match &self.store_value {
            None => {
                self.set_boxed_value(Some(crate::graph::item_arena::alloc_current(Box::new(
                    resolved,
                ))));
            }
            Some(store) => {
                self.set_boxed_value(Some(crate::graph::item_arena::alloc_current(Box::new(
                    SetMemberActionItem::new(
                        None,
                        None,
                        resolved.object,
                        resolved.member_name,
                        *store,
                    ),
                ))));
            }
        }
        true
    }

    /// Sets definition flag (Java `setDefinition`).
    pub fn set_definition(&mut self, definition: bool) {
        self.definition = definition;
    }

    /// Sets the store value (Java `setStoreValue`).
    pub fn set_store_value(&mut self, store_value: Option<crate::graph::item_arena::ItemId>) {
        self.store_value = store_value;
    }

    /// Variable name (Java `getVariableName`).
    #[must_use]
    pub fn get_variable_name(&self) -> &str {
        &self.variable_name
    }

    /// Sets the source position (Java `setPosition`).
    pub fn set_position(&mut self, position: i32) {
        self.position = position;
    }

    /// Source position (Java `getPosition`).
    #[must_use]
    pub fn get_position(&self) -> i32 {
        self.position
    }

    /// Whether a definition (Java `isDefinition`).
    #[must_use]
    pub fn is_definition(&self) -> bool {
        self.definition
    }

    /// Sets the boxed value, syncing precedence (Java
    /// `setBoxedValue`).
    pub fn set_boxed_value(&mut self, boxed: Option<crate::graph::item_arena::ItemId>) {
        if let Some(precedence) = boxed.and_then(|item_id| {
            crate::graph::item_arena::with_item(item_id, |item| item.base().precedence)
        }) {
            self.action_item.base.precedence = precedence;
        }
        self.boxed_value = boxed;
    }

    /// Boxed value (Java `getBoxedValue`).
    #[must_use]
    pub fn get_boxed_value(&self) -> Option<crate::graph::item_arena::ItemId> {
        self.boxed_value
    }

    /// Store value (Java `getStoreValue`).
    #[must_use]
    pub fn get_store_value(&self) -> Option<crate::graph::item_arena::ItemId> {
        self.store_value
    }
}

impl SimpleValue for VariableActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}

impl ActionItem for VariableActionItem {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.action_item
    }
}

impl GraphTargetItem for VariableActionItem {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn get_through_not_compilable<'a>(
        &self,
        self_id: crate::graph::item_arena::ItemId,
    ) -> Option<crate::graph::item_arena::ItemId> {
        Some(self_id)
    }

    fn base(&self) -> &TargetBase {
        &self.action_item.base
    }

    fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.action_item.base
    }

    fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        if let Some(store) = &self.store_value {
            visitor.visit(*store);
        }
        if let Some(boxed) = &self.boxed_value {
            visitor.visit(*boxed);
        }
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let mut out = String::new();
        if let Some(boxed) = &self.boxed_value {
            out.push_str(
                &crate::graph::item_arena::with_item(*boxed, |item| {
                    item.tokens_try_with(*boxed, local_data, "", false)
                })
                .map_or_default(|tokens| tokens.render_as2()),
            );
        }
        ItemTokens::literal_as2(&out)
    }

    fn has_return_value(&self) -> bool {
        !self.definition
    }

    fn needs_semicolon(&self) -> bool {
        self.definition
    }

    fn return_type(
        &self,
        _self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        crate::graph::item_arena::alloc_current(TypeItem::unbounded_boxed())
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.arena_copy())
    }

    fn arena_deep_copy(
        &self,
        arena: &mut crate::graph::item_arena::ItemArena,
    ) -> crate::graph::item_arena::ItemId {
        let copied = self.arena_copy_mapped(arena);
        arena.alloc(Box::new(copied))
    }

    fn arena_shallow_copy(
        &self,
        arena: &mut crate::graph::item_arena::ItemArena,
    ) -> crate::graph::item_arena::ItemId {
        arena.alloc(Box::new(self.arena_copy()))
    }
}
