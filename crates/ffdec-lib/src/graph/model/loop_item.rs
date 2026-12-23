// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model.LoopItem` (abstract
//! base for loops): here the shared base struct [`LoopItemBase`]
//! (Java `loop` field) plus the [`LoopItem`] trait for its abstract
//! methods (`hasBaseBody`/`getBaseBodyCommands`).

use std::rc::Rc;

use crate::graph::graph_target_dialect::GraphTargetDialect;
use crate::graph::graph_target_item::{NOPRECEDENCE, TargetBase};
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::SourceId;
use crate::graph::item_enum::GraphItem;
use crate::graph::loop_::LoopRef;

/// Loop item interface (Java abstract `LoopItem` methods).
pub trait LoopItem {
    /// The loop (Java `loop` field via [`LoopItemBase`]).
    fn loop_ref(&self) -> &LoopRef;
    /// Whether the loop has a base body (Java `hasBaseBody()`).
    fn has_base_body(&self) -> bool;
    /// Base body commands (Java `getBaseBodyCommands()`; `None`
    /// for Java `null`, e.g. `SwitchItem`).
    fn get_base_body_commands(&self) -> Option<Vec<ItemId>>;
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
        src: Option<SourceId>,
        line_start_ins: Option<SourceId>,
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

/// Views an item as a loop item (Java `instanceof LoopItem`),
/// dispatching over the concrete loop item types.
fn loop_item_of_graph_item(item: &GraphItem) -> Option<&dyn LoopItem> {
    use crate::graph::model::dowhile_item::DoWhileItem;
    use crate::graph::model::for_item::ForItem;
    use crate::graph::model::switch_item::SwitchItem;
    use crate::graph::model::universal_loop_item::UniversalLoopItem;
    use crate::graph::model::while_item::WhileItem;

    if let Some(v) = item.as_item::<WhileItem>() {
        return Some(v);
    }
    if let Some(v) = item.as_item::<DoWhileItem>() {
        return Some(v);
    }
    if let Some(v) = item.as_item::<ForItem>() {
        return Some(v);
    }
    if let Some(v) = item.as_item::<SwitchItem>() {
        return Some(v);
    }
    if let Some(v) = item.as_item::<UniversalLoopItem>() {
        return Some(v);
    }
    None
}

/// Loop ref of a loop item in `arena` (Java
/// `instanceof LoopItem` dispatch).
#[must_use]
pub fn loop_ref_of(arena: &ItemArena, item_id: ItemId) -> Option<LoopRef> {
    loop_item_of_graph_item(arena.get(item_id)).map(|li| li.loop_ref().clone())
}

/// `(loop id, has_base_body)` of a loop item in `arena`.
#[must_use]
pub fn loop_info_of(arena: &ItemArena, item_id: ItemId) -> Option<(i64, bool)> {
    loop_item_of_graph_item(arena.get(item_id))
        .map(|li| (li.loop_ref().borrow().id, li.has_base_body()))
}
