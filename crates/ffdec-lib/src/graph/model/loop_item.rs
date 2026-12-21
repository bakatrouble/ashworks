// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model.LoopItem` (abstract
//! base for loops): here the shared base struct [`LoopItemBase`]
//! (Java `loop` field) plus the [`LoopItem`] trait for its abstract
//! methods (`hasBaseBody`/`getBaseBodyCommands`).

use std::rc::Rc;

use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_target_dialect::GraphTargetDialect;
use crate::graph::graph_target_item::{GraphTargetItem, NOPRECEDENCE, TargetBase};
use crate::graph::item_arena::ItemId;
use crate::graph::loop_::LoopRef;

/// Loop item interface (Java abstract `LoopItem` methods).
pub trait LoopItem: GraphTargetItem {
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

/// Views an item as a loop item (Java `instanceof LoopItem`),
/// dispatching over the concrete loop item types.
#[must_use]
pub fn as_loop_item(item: &dyn GraphTargetItem) -> Option<&dyn LoopItem> {
    use std::any::TypeId;

    use crate::graph::model::dowhile_item::DoWhileItem;
    use crate::graph::model::for_item::ForItem;
    use crate::graph::model::switch_item::SwitchItem;
    use crate::graph::model::universal_loop_item::UniversalLoopItem;
    use crate::graph::model::while_item::WhileItem;

    let type_id = item.as_any().type_id();
    if type_id == TypeId::of::<WhileItem>() {
        return item
            .as_any()
            .downcast_ref::<WhileItem>()
            .map(|v| v as &dyn LoopItem);
    }
    if type_id == TypeId::of::<DoWhileItem>() {
        return item
            .as_any()
            .downcast_ref::<DoWhileItem>()
            .map(|v| v as &dyn LoopItem);
    }
    if type_id == TypeId::of::<ForItem>() {
        return item
            .as_any()
            .downcast_ref::<ForItem>()
            .map(|v| v as &dyn LoopItem);
    }
    if type_id == TypeId::of::<SwitchItem>() {
        return item
            .as_any()
            .downcast_ref::<SwitchItem>()
            .map(|v| v as &dyn LoopItem);
    }
    if type_id == TypeId::of::<UniversalLoopItem>() {
        return item
            .as_any()
            .downcast_ref::<UniversalLoopItem>()
            .map(|v| v as &dyn LoopItem);
    }
    None
}
