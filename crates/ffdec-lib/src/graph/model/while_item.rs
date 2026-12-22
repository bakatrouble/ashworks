// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model.WhileItem`.
//!
//! The `spaceBeforeParenthesesWhileParentheses` formatting check
//! is deferred with `CodeFormatting` (default writer has no
//! formatting config; Java default formatting adds no space
//! there — verified against `CodeFormatting` defaults in its
//! slice).

use std::any::Any;
use std::cell::Cell;
use std::rc::Rc;

use crate::graph::block::{Block, collect_breaks, collect_continues};
use crate::graph::graph_target_dialect::GraphTargetDialect;
use crate::graph::graph_target_item::{GraphTargetItem, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_arena::{ItemId, current_arena};
use crate::graph::loop_::LoopRef;
use crate::graph::model::break_item::BreakItem;
use crate::graph::model::continue_item::ContinueItem;
use crate::graph::model::loop_item::{LoopItem, LoopItemBase};
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

/// While statement (Java `WhileItem`).
#[derive(Debug)]
pub struct WhileItem {
    loop_base: LoopItemBase,
    /// Expression (Java `expression`).
    pub expression: Option<Vec<ItemId>>,
    /// Commands (Java `commands`).
    pub commands: Option<Vec<ItemId>>,
    label_used: Cell<bool>,
}

impl WhileItem {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            loop_base: self.loop_base.clone(),
            expression: self
                .expression
                .as_ref()
                .map(|v| v.iter().map(|id| arena.copy_subtree(*id)).collect()),
            commands: self
                .commands
                .as_ref()
                .map(|v| v.iter().map(|id| arena.copy_subtree(*id)).collect()),
            label_used: self.label_used.clone(),
        }
    }
}

impl WhileItem {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            loop_base: self.loop_base.clone(),
            expression: self.expression.clone(),
            commands: self.commands.clone(),
            label_used: self.label_used.clone(),
        }
    }
}

impl WhileItem {
    /// Constructs a while item (Java constructor).
    pub fn new(
        dialect: Option<Rc<dyn GraphTargetDialect>>,
        src: Option<crate::graph::item_arena::SourceId>,
        line_start_ins: Option<crate::graph::item_arena::SourceId>,
        loop_: LoopRef,
        expression: Option<Vec<ItemId>>,
        commands: Option<Vec<ItemId>>,
    ) -> Self {
        Self {
            loop_base: LoopItemBase::new(dialect, src, line_start_ins, loop_),
            expression,
            commands,
            label_used: Cell::new(false),
        }
    }

    /// Shared loop state.
    pub fn loop_base(&self) -> &LoopItemBase {
        &self.loop_base
    }

    /// Whether the loop label was used in the last nul pass.
    pub fn label_used(&self) -> bool {
        self.label_used.get()
    }
}

impl SimpleValue for WhileItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}

impl LoopItem for WhileItem {
    fn loop_ref(&self) -> &LoopRef {
        &self.loop_base.loop_
    }

    fn has_base_body(&self) -> bool {
        true
    }

    fn get_base_body_commands(&self) -> Option<Vec<ItemId>> {
        self.commands.clone()
    }
}

impl Block for WhileItem {
    fn get_subs(&self) -> Vec<Vec<ItemId>> {
        let mut ret = Vec::new();
        if let Some(expression) = &self.expression {
            ret.push(expression.clone());
        }
        if let Some(commands) = &self.commands {
            ret.push(commands.clone());
        }
        ret
    }

    fn get_subs_mut(&mut self) -> Vec<&mut Vec<ItemId>> {
        let mut ret: Vec<&mut Vec<ItemId>> = Vec::new();
        if let Some(expression) = &mut self.expression {
            ret.push(expression);
        }
        if let Some(commands) = &mut self.commands {
            ret.push(commands);
        }
        ret
    }

    fn get_subs_ref(&self) -> Vec<&Vec<ItemId>> {
        let mut ret: Vec<&Vec<ItemId>> = Vec::new();
        if let Some(expression) = &self.expression {
            ret.push(expression);
        }
        if let Some(commands) = &self.commands {
            ret.push(commands);
        }
        ret
    }

    fn get_continues(&self) -> Vec<ContinueItem> {
        self.commands
            .as_ref()
            .map_or_else(Vec::new, |commands| collect_continues(commands))
    }

    fn get_breaks(&self) -> Vec<BreakItem> {
        self.commands
            .as_ref()
            .map_or_else(Vec::new, |commands| collect_breaks(commands))
    }
}

impl WhileItem {}

impl GraphTargetItem for WhileItem {
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn get_through_not_compilable<'a>(
        &self,
        self_id: crate::graph::item_arena::ItemId,
    ) -> Option<crate::graph::item_arena::ItemId> {
        Some(self_id)
    }

    fn base(&self) -> &TargetBase {
        self.loop_base.base()
    }

    fn base_mut(&mut self) -> &mut TargetBase {
        self.loop_base.base_mut()
    }

    fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        if let Some(expression) = &self.expression
            && let Some(arena) = current_arena()
        {
            let _arena = arena.borrow();
            for id in expression {
                visitor.visit(*id);
            }
        }
        if let Some(commands) = &self.commands
            && let Some(arena) = current_arena()
        {
            let _arena = arena.borrow();
            for id in commands {
                visitor.visit(*id);
            }
        }
    }

    fn visit_children_no_block(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        if let Some(expression) = &self.expression
            && let Some(arena) = current_arena()
        {
            let _arena = arena.borrow();
            for id in expression {
                visitor.visit(*id);
            }
        }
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
