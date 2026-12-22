// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model.UniversalLoopItem`:
//! a `WhileItem` with a constant-true expression, implementing
//! `Block` (Java extends `WhileItem`).

use std::any::Any;
use std::rc::Rc;

use crate::graph::block::Block;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_target_dialect::GraphTargetDialect;
use crate::graph::graph_target_item::{GraphTargetItem, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_arena::ItemId;
use crate::graph::loop_::LoopRef;
use crate::graph::model::break_item::BreakItem;
use crate::graph::model::continue_item::ContinueItem;
use crate::graph::model::loop_item::LoopItem;
use crate::graph::model::true_item::TrueItem;
use crate::graph::model::while_item::WhileItem;
use crate::graph::simple_value::SimpleValue;

/// Universal loop item (Java `UniversalLoopItem`).
#[derive(Debug)]
pub struct UniversalLoopItem {
    while_item: WhileItem,
}

impl UniversalLoopItem {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            while_item: self.while_item.arena_copy_mapped(arena),
        }
    }
}

impl UniversalLoopItem {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            while_item: self.while_item.arena_copy(),
        }
    }
}

impl UniversalLoopItem {
    /// Constructs a universal loop (Java constructor: expression
    /// is a single `TrueItem`).
    pub fn new(
        dialect: Option<Rc<dyn GraphTargetDialect>>,
        src: Option<crate::graph::item_arena::SourceId>,
        line_start_ins: Option<crate::graph::item_arena::SourceId>,
        loop_: LoopRef,
        commands: Option<Vec<ItemId>>,
    ) -> Self {
        Self {
            while_item: WhileItem::new(
                dialect.clone(),
                src,
                line_start_ins,
                loop_,
                Some(vec![crate::graph::item_arena::alloc_current(Box::new(
                    TrueItem::new(dialect, src, line_start_ins),
                ))]),
                commands,
            ),
        }
    }

    /// The wrapped while item.
    /// Takes the commands out (Java `commands` field, initially
    /// an empty list; taken so `printGraph`/`handleLoop` can
    /// process them as a checked-out list).
    pub fn take_commands(&mut self) -> Vec<ItemId> {
        self.while_item.commands.take().unwrap_or_default()
    }

    /// Puts commands back (Java `commands` field assignment).
    pub fn set_commands(&mut self, commands: Vec<ItemId>) {
        self.while_item.commands = Some(commands);
    }

    /// The wrapped while item (Java superclass fields).
    pub fn while_item(&self) -> &WhileItem {
        &self.while_item
    }
}

impl SimpleValue for UniversalLoopItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}

impl LoopItem for UniversalLoopItem {
    fn loop_ref(&self) -> &LoopRef {
        self.while_item.loop_ref()
    }

    fn has_base_body(&self) -> bool {
        self.while_item.has_base_body()
    }

    fn get_base_body_commands(&self) -> Option<Vec<ItemId>> {
        self.while_item.get_base_body_commands()
    }
}

impl Block for UniversalLoopItem {
    fn get_continues(&self) -> Vec<ContinueItem> {
        self.while_item.get_continues()
    }

    fn get_breaks(&self) -> Vec<BreakItem> {
        self.while_item.get_breaks()
    }

    fn get_subs(&self) -> Vec<Vec<ItemId>> {
        self.while_item.get_subs()
    }

    fn get_subs_mut(&mut self) -> Vec<&mut Vec<ItemId>> {
        self.while_item.get_subs_mut()
    }

    fn get_subs_ref(&self) -> Vec<&Vec<ItemId>> {
        self.while_item.get_subs_ref()
    }
}

impl GraphTargetItem for UniversalLoopItem {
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
        self.while_item.base()
    }

    fn base_mut(&mut self) -> &mut TargetBase {
        self.while_item.base_mut()
    }

    fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        self.while_item.visit_children(visitor);
    }

    fn needs_semicolon(&self) -> bool {
        self.while_item.needs_semicolon()
    }

    fn has_return_value(&self) -> bool {
        self.while_item.has_return_value()
    }

    fn return_type(
        &self,
        self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        let while_id =
            crate::graph::item_arena::alloc_current(Box::new(self.while_item.arena_copy()));
        crate::graph::item_arena::with_item(while_id, |item| item.return_type(while_id))
            .unwrap_or(self_id)
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.arena_copy())
    }

    fn get_first_part(&self) -> Option<GraphPartRef> {
        self.while_item.get_first_part()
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
