// SPDX-License-Identifier: LGPL-3.0-or-later
//! Ports of the literal-string command items
//! (`GotoFrame`, `GotoLabel`, `GetURL`, `SetTarget`).
//! `toSource` deferred throughout.
//!
//! Documented deviations: `spaceBeforeCallParenthesis`
//! landed (6e-110); string escaping reuses the port's
//! `escape_action_script_string` (Java
//! `Helper.escapeActionScriptString`).

mod copy_impl;
mod string_command_macro;

use std::any::Any;

pub(crate) use string_command_macro::string_command;

use crate::flash::abc::avm2::model::string_avm2_item::escape_action_script_string;
use crate::graph::graph_target_item::{GraphTargetItem, PRECEDENCE_PRIMARY, TargetBase};
use crate::graph::item_arena::{ItemArena, ItemId};
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::action_item::{ActionItem, ActionItemBase};
string_command!(
    GotoLabelActionItem,
    label,
    "gotoAndStop",
    "Goto label (Java `GotoLabelActionItem`)."
);
string_command!(
    SetTargetActionItem,
    target,
    "tellTarget",
    "Set target (Java `SetTargetActionItem`)."
);

/// Goto frame by index (Java `GotoFrameActionItem`).
#[derive(Debug)]
pub struct GotoFrameActionItem {
    action_item: ActionItemBase,
    /// Zero-based frame index (Java `frame`).
    pub frame: i32,
}

impl GotoFrameActionItem {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<crate::graph::item_arena::SourceId>,
        line_start_ins: Option<crate::graph::item_arena::SourceId>,
        frame: i32,
    ) -> Self {
        Self {
            action_item: ActionItemBase::with_precedence(
                instruction,
                line_start_ins,
                PRECEDENCE_PRIMARY,
            ),
            frame,
        }
    }
}

impl GraphTargetItem for GotoFrameActionItem {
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

    fn tokens(&self, _local_data: &LocalData) -> ItemTokens {
        let frame = (self.frame + 1).to_string();
        ItemTokens::literal_as2(&format!("gotoAndStop({frame})"))
    }

    fn has_side_effect(&self) -> bool {
        true
    }

    fn has_return_value(&self) -> bool {
        false
    }

    fn return_type(
        &self,
        _self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        crate::graph::item_arena::alloc_current(TypeItem::unbounded_boxed())
    }

    fn item_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        other
            .as_any()
            .downcast_ref::<GotoFrameActionItem>()
            .is_some_and(|other_item| self.frame == other_item.frame)
    }

    fn value_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        self.item_equals(other)
    }

    fn arena_deep_copy(&self, arena: &mut ItemArena) -> ItemId {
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

impl ActionItem for GotoFrameActionItem {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.action_item
    }
}

impl SimpleValue for GotoFrameActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}

/// Get URL with literal strings (Java
/// `GetURLActionItem`).
#[derive(Debug)]
pub struct GetURLActionItem {
    action_item: ActionItemBase,
    /// URL literal (Java `urlString`).
    pub url_string: String,
    /// Target literal (Java `targetString`).
    pub target_string: String,
}

impl GetURLActionItem {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<crate::graph::item_arena::SourceId>,
        line_start_ins: Option<crate::graph::item_arena::SourceId>,
        url_string: String,
        target_string: String,
    ) -> Self {
        Self {
            action_item: ActionItemBase::with_precedence(
                instruction,
                line_start_ins,
                PRECEDENCE_PRIMARY,
            ),
            url_string,
            target_string,
        }
    }
}

impl GraphTargetItem for GetURLActionItem {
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

    fn tokens(&self, _local_data: &LocalData) -> ItemTokens {
        let url_text = format!("\"{}\"", escape_action_script_string(&self.url_string));
        let target_toks: String = (if self.target_string.is_empty() {
            None
        } else {
            let text = format!(", \"{}\"", escape_action_script_string(&self.target_string));
            Some(ItemTokens::literal_as2(&text).render_as2())
        })
        .unwrap_or_default();
        ItemTokens::literal_as2(&format!("getURL({url_text}{target_toks})"))
    }

    fn has_side_effect(&self) -> bool {
        true
    }

    fn has_return_value(&self) -> bool {
        false
    }

    fn return_type(
        &self,
        _self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        crate::graph::item_arena::alloc_current(TypeItem::unbounded_boxed())
    }

    fn item_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        match other.as_any().downcast_ref::<GetURLActionItem>() {
            Some(other_item) => {
                self.url_string == other_item.url_string
                    && self.target_string == other_item.target_string
            }
            None => false,
        }
    }

    fn value_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        self.item_equals(other)
    }

    fn arena_deep_copy(&self, arena: &mut ItemArena) -> ItemId {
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

impl ActionItem for GetURLActionItem {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.action_item
    }
}

impl SimpleValue for GetURLActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}
