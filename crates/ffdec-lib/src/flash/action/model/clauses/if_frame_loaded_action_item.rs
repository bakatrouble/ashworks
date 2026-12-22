// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.action.model.clauses.IfFrameLoadedActionItem`
//! (`toSource` deferred with `ActionSourceGenerator`).
//!
//! Documented deviations: `spaceBeforeCallParenthesis`
//! dropped (no plain-core writer equivalent).

use std::any::Any;

use crate::graph::block::{Block, collect_breaks, collect_continues};
use crate::graph::graph_target_item::{GraphTargetItem, NOPRECEDENCE, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_arena::{ItemId, current_arena};
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::break_item::BreakItem;
use crate::graph::model::continue_item::ContinueItem;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::super::action_item::{ActionItem, ActionItemBase};

/// If frame loaded (Java `IfFrameLoadedActionItem`).
#[derive(Debug)]
pub struct IfFrameLoadedActionItem {
    action_item: ActionItemBase,
    actions: Vec<ItemId>,
    frame: crate::graph::item_arena::ItemId,
}

impl IfFrameLoadedActionItem {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            action_item: self.action_item.clone(),
            actions: self
                .actions
                .iter()
                .map(|id| arena.copy_subtree(*id))
                .collect(),
            frame: arena.copy_subtree(self.frame),
        }
    }
}

impl IfFrameLoadedActionItem {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            action_item: self.action_item.clone(),
            actions: self.actions.clone(),
            frame: self.frame,
        }
    }
}

impl IfFrameLoadedActionItem {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        frame: crate::graph::item_arena::ItemId,
        actions: Vec<ItemId>,
        instruction: Option<crate::graph::item_arena::SourceId>,
        line_start_ins: Option<crate::graph::item_arena::SourceId>,
    ) -> Self {
        Self {
            action_item: ActionItemBase::with_precedence(instruction, line_start_ins, NOPRECEDENCE),
            actions,
            frame,
        }
    }

    /// Frame operand (Java `getFrame`).
    #[must_use]
    pub fn get_frame(&self) -> crate::graph::item_arena::ItemRc {
        crate::graph::unit_arena::must_rc(self.frame)
    }

    /// Frame operand id (Java `getFrame` by arena handle).
    #[must_use]
    pub fn frame_id(&self) -> crate::graph::item_arena::ItemId {
        self.frame
    }

    /// Body actions (Java `getActions`).
    #[must_use]
    pub fn get_actions(&self) -> &[ItemId] {
        &self.actions
    }
}

impl GraphTargetItem for IfFrameLoadedActionItem {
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
        visitor.visit(self.frame);
        if let Some(arena) = current_arena() {
            let _arena = arena.borrow();
            for id in &self.actions {
                visitor.visit(*id);
            }
        }
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let frame_toks = crate::graph::item_arena::with_item(self.frame, |item| {
            item.tokens(local_data).render_as2()
        })
        .unwrap_or_default();
        let actions_toks = match current_arena() {
            Some(_arena) => {
                crate::graph::graph::Graph::graph_to_tokens(&self.actions, local_data).render_as2()
            }
            None => String::new(),
        };
        ItemTokens::literal_as2(&format!(
            "ifFrameLoaded({frame_toks}) {}",
            crate::graph::item_tokens::braced_text(&actions_toks)
        ))
    }

    fn needs_semicolon(&self) -> bool {
        false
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

impl ActionItem for IfFrameLoadedActionItem {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.action_item
    }
}

impl SimpleValue for IfFrameLoadedActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}

impl Block for IfFrameLoadedActionItem {
    fn get_subs(&self) -> Vec<Vec<ItemId>> {
        vec![self.actions.clone()]
    }

    fn get_subs_mut(&mut self) -> Vec<&mut Vec<ItemId>> {
        vec![&mut self.actions]
    }

    fn get_subs_ref(&self) -> Vec<&Vec<ItemId>> {
        vec![&self.actions]
    }

    fn get_continues(&self) -> Vec<ContinueItem> {
        collect_continues(&self.actions)
    }

    fn get_breaks(&self) -> Vec<BreakItem> {
        collect_breaks(&self.actions)
    }
}
