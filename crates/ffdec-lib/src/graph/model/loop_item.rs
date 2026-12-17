// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model.LoopItem` (abstract
//! base for loops): here the shared base struct [`LoopItemBase`]
//! (Java `loop` field) plus the [`LoopItem`] trait for its abstract
//! methods (`hasBaseBody`/`getBaseBodyCommands`).

use std::rc::Rc;

use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_target_dialect::GraphTargetDialect;
use crate::graph::graph_target_item::{GraphTargetItem, NOPRECEDENCE, TargetBase};
use crate::graph::loop_::LoopRef;

/// Loop item interface (Java abstract `LoopItem` methods).
pub trait LoopItem: GraphTargetItem {
    /// The loop (Java `loop` field via [`LoopItemBase`]).
    fn loop_ref(&self) -> &LoopRef;
    /// Whether the loop has a base body (Java `hasBaseBody()`).
    fn has_base_body(&self) -> bool;
    /// Base body commands (Java `getBaseBodyCommands()`; `None`
    /// for Java `null`, e.g. `SwitchItem`).
    fn get_base_body_commands(&self) -> Option<Vec<Box<dyn GraphTargetItem>>>;
}

/// Shared loop-item state (Java `LoopItem` fields).
#[derive(Debug, Clone)]
pub struct LoopItemBase {
    base: TargetBase,
    /// Loop (Java `loop`).
    pub loop_: LoopRef,
}

impl LoopItemBase {
    /// Constructs the shared state (Java `LoopItem` constructor).
    pub fn new(
        dialect: Option<Rc<dyn GraphTargetDialect>>,
        src: Option<Rc<dyn GraphSourceItem>>,
        line_start_ins: Option<Rc<dyn GraphSourceItem>>,
        loop_: LoopRef,
    ) -> Self {
        Self {
            base: TargetBase::new(dialect, src, line_start_ins, NOPRECEDENCE, None),
            loop_,
        }
    }

    /// Shared base state.
    #[must_use]
    pub fn base(&self) -> &TargetBase {
        &self.base
    }

    /// Mutable shared base state.
    pub fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.base
    }

    /// Loop id (Java `loop.id`).
    #[must_use]
    pub fn loop_id(&self) -> i64 {
        self.loop_.borrow().id
    }
}
