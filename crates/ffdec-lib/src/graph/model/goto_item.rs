// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model.GotoItem`
//! (implements `Block` with direct-children collectors, as in
//! Java).

use std::any::Any;
use std::rc::Rc;

use crate::graph::block::{Block, collect_breaks, collect_continues};
use crate::graph::graph_target_dialect::GraphTargetDialect;
use crate::graph::graph_target_item::{GraphTargetItem, PRECEDENCE_PRIMARY, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_arena::{ItemId, current_arena};
use crate::graph::model::break_item::BreakItem;
use crate::graph::model::continue_item::ContinueItem;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

/// Goto item (Java `GotoItem`).
#[derive(Debug)]
pub struct GotoItem {
    base: TargetBase,
    /// Label name (Java `labelName`).
    pub label_name: Option<String>,
    /// Target commands (Java `targetCommands`, null until set).
    pub target_commands: Option<Vec<ItemId>>,
}

impl GotoItem {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            base: self.base.clone(),
            label_name: self.label_name.clone(),
            target_commands: self
                .target_commands
                .as_ref()
                .map(|v| v.iter().map(|id| arena.copy_subtree(*id)).collect()),
        }
    }
}

impl GotoItem {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            base: self.base.clone(),
            label_name: self.label_name.clone(),
            target_commands: self.target_commands.clone(),
        }
    }
}

impl GotoItem {
    /// Constructs a goto item (Java constructor).
    #[must_use]
    pub fn new(
        dialect: Option<Rc<dyn GraphTargetDialect>>,
        src: Option<crate::graph::item_arena::SourceId>,
        line_start_ins: Option<crate::graph::item_arena::SourceId>,
        label_name: Option<String>,
    ) -> Self {
        Self {
            base: TargetBase::new(dialect, src, line_start_ins, PRECEDENCE_PRIMARY, None),
            label_name,
            target_commands: None,
        }
    }
}

impl SimpleValue for GotoItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}

impl Block for GotoItem {
    fn get_continues(&self) -> Vec<ContinueItem> {
        // Java: direct children only (no recursion).
        self.target_commands
            .as_ref()
            .map_or_else(Vec::new, |commands| collect_continues(commands))
    }

    fn get_breaks(&self) -> Vec<BreakItem> {
        self.target_commands
            .as_ref()
            .map_or_else(Vec::new, |commands| collect_breaks(commands))
    }

    fn get_subs(&self) -> Vec<Vec<ItemId>> {
        match &self.target_commands {
            Some(commands) => vec![commands.clone()],
            None => Vec::new(),
        }
    }

    fn get_subs_mut(&mut self) -> Vec<&mut Vec<ItemId>> {
        match &mut self.target_commands {
            Some(commands) => vec![commands],
            None => Vec::new(),
        }
    }

    fn get_subs_ref(&self) -> Vec<&Vec<ItemId>> {
        match &self.target_commands {
            Some(commands) => vec![commands],
            None => Vec::new(),
        }
    }
}

impl GotoItem {}

impl GraphTargetItem for GotoItem {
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
        &self.base
    }

    fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.base
    }

    fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        if let Some(commands) = &self.target_commands
            && let Some(arena) = current_arena()
        {
            let _arena = arena.borrow();
            for id in commands {
                visitor.visit(*id);
            }
        }
    }

    fn visit_children_no_block(&self, _visitor: &mut dyn GraphTargetVisitorInterface) {
        // Java visitNoBlock: empty.
    }

    fn needs_semicolon(&self) -> bool {
        self.target_commands.is_none()
    }

    fn needs_new_line(&self) -> bool {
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
