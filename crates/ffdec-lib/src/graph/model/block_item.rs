// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model.BlockItem`.
//!
//! Java prints commands via `Graph.graphToString`; that static
//! lands with the `Graph` slice — here `append_commands` with
//! `prev_line_item = None`, `as_block = false` (the same call
//! `graphToString` makes) is used between `startBlock`/`endBlock`.

use std::any::Any;
use std::rc::Rc;

use crate::graph::graph_target_dialect::GraphTargetDialect;
use crate::graph::graph_target_item::{GraphTargetItem, PRECEDENCE_PRIMARY, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

/// Block item (Java `BlockItem`).
#[derive(Debug)]
pub struct BlockItem {
    base: TargetBase,
    /// Commands (Java `commands`, package-private in Java).
    pub commands: Vec<crate::graph::item_arena::ItemId>,
}

impl BlockItem {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            base: self.base.clone(),
            commands: self
                .commands
                .iter()
                .map(|id| arena.copy_subtree(*id))
                .collect(),
        }
    }
}

impl BlockItem {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            base: self.base.clone(),
            commands: self.commands.clone(),
        }
    }
}

impl BlockItem {
    /// Constructs a block item (Java constructor).
    #[must_use]
    pub fn new(
        dialect: Option<Rc<dyn GraphTargetDialect>>,
        src: Option<crate::graph::item_arena::SourceId>,
        line_start_ins: Option<crate::graph::item_arena::SourceId>,
        commands: Vec<crate::graph::item_arena::ItemId>,
    ) -> Self {
        Self {
            base: TargetBase::new(dialect, src, line_start_ins, PRECEDENCE_PRIMARY, None),
            commands,
        }
    }
}

impl SimpleValue for BlockItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}

impl BlockItem {}

impl GraphTargetItem for BlockItem {
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn get_through_not_compilable(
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
        visitor.visit_all(&self.commands);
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
