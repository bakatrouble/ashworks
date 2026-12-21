// SPDX-License-Identifier: LGPL-3.0-or-later
//! Closed-enum output node storage (storage flip).
//!
//! The graph output queue, `CmdList` and part command lists store
//! [`Node`] instead of bare `Box<dyn GraphTargetItem>`. Each node
//! carries its shared IR expression ([`ExprRef`]) when the
//! producer recorded one, and its classification ([`NodeKind`])
//! computed once at the storage boundary by matching the closed
//! enum / item family in one place. Output scans match
//! [`NodeKind`] (`ir::shape`/query) instead of repeating
//! `Any::downcast_ref` chains per step.
//!
//! Transitional dual-carry: until each consumer is flipped to
//! read the IR node directly, a node keeps the legacy payload
//! it was built from (S4 deletes it). Mutating consumers reach
//! it through `DerefMut`; clones share the IR `Rc` and deep-clone
//! the legacy payload exactly like the old `clone_box` path.

use std::fmt;
use std::ops::Deref;

use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::item_arena::{ItemId, ItemRc};
use crate::ir::ExprRef;

/// Closed classification of an output command (Java `instanceof`
/// checks in output scans, centralised here).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeKind {
    /// Plain expression/command item (not a block or push).
    Plain,
    /// Java `Block` family (if/loop/switch/try/goto).
    If,
    /// While loop.
    While,
    /// Do-while loop.
    DoWhile,
    /// For loop.
    For,
    /// Switch/switch cases.
    Switch,
    /// Goto item.
    Goto,
    /// Universal loop.
    UniversalLoop,
    /// For-in loop.
    ForIn,
    /// For-each-in loop.
    ForEachIn,
    /// Try statement.
    Try,
    /// `PushItem`.
    Push,
    /// `MarkItem`.
    Mark,
}

impl NodeKind {
    /// Whether this kind is a Java `Block` (mirrors
    /// `block::is_block_item`'s concrete type list).
    #[must_use]
    pub fn is_block(self) -> bool {
        matches!(
            self,
            Self::If
                | Self::While
                | Self::DoWhile
                | Self::For
                | Self::Switch
                | Self::Goto
                | Self::UniversalLoop
                | Self::ForIn
                | Self::ForEachIn
                | Self::Try
        )
    }

    /// Whether this kind is a `PushItem`.
    #[must_use]
    pub fn is_push(self) -> bool {
        self == Self::Push
    }
}

/// Output command node: shared IR node, closed classification,
/// the transitional legacy payload held as the arena slot
/// handle, and its arena id. Node clones share the slot;
/// mutation goes through the arena (`with_item_mut` /
/// `replace_in_place` on `id`), mirroring Java list aliasing.
pub struct Node {
    kind: NodeKind,
    ir: Option<ExprRef>,
    legacy: ItemRc,
    id: ItemId,
}

impl Node {
    /// Wraps a legacy item, classifying it once at the storage
    /// boundary and carrying its recorded IR when present.
    /// The box is allocated into the current unit arena.
    #[must_use]
    pub fn from_legacy(legacy: Box<dyn GraphTargetItem>) -> Self {
        let kind = classify_legacy(legacy.as_ref());
        let ir = legacy.base().recorded_ir.clone();
        let id = crate::graph::item_arena::alloc_current(legacy);
        Self {
            kind,
            ir,
            legacy: crate::graph::unit_arena::must_rc(id),
            id,
        }
    }

    /// Wraps an arena item id directly (no box round-trip).
    #[must_use]
    pub fn from_id(id: ItemId) -> Self {
        let rc = crate::graph::unit_arena::must_rc(id);
        Self {
            kind: classify_legacy(&**rc),
            ir: rc.base().recorded_ir.clone(),
            legacy: rc,
            id,
        }
    }

    /// The arena id of the legacy payload.
    #[must_use]
    pub fn id(&self) -> ItemId {
        self.id
    }

    /// The arena slot handle of the legacy payload.
    #[must_use]
    pub fn slot_rc(&self) -> ItemRc {
        self.legacy.clone()
    }

    /// Unwraps into the arena id (the flip boundary).
    #[must_use]
    pub fn into_id(self) -> ItemId {
        self.id
    }

    /// Closed classification of this node.
    #[must_use]
    pub fn kind(&self) -> NodeKind {
        self.kind
    }

    /// Shared IR expression carried by this node, if recorded.
    #[must_use]
    pub fn ir(&self) -> Option<&ExprRef> {
        self.ir.as_ref()
    }

    /// Replaces the carried IR expression.
    pub fn set_ir(&mut self, ir: Option<ExprRef>) {
        self.ir = ir;
    }

    /// Whether this node is a Java `Block`.
    #[must_use]
    pub fn is_block(&self) -> bool {
        self.kind.is_block()
    }

    /// Borrowed legacy payload (transitional).
    #[must_use]
    pub fn legacy(&self) -> &dyn GraphTargetItem {
        &**self.legacy
    }

    /// Unwraps the legacy payload at the compatibility boundary.
    #[must_use]
    pub fn into_legacy(self) -> Box<dyn GraphTargetItem> {
        crate::graph::item_arena::clone_id(self.id)
    }
}

impl Deref for Node {
    type Target = dyn GraphTargetItem;

    fn deref(&self) -> &Self::Target {
        &**self.legacy
    }
}

impl AsRef<dyn GraphTargetItem> for Node {
    fn as_ref(&self) -> &(dyn GraphTargetItem + 'static) {
        &**self.legacy
    }
}

impl Clone for Node {
    fn clone(&self) -> Self {
        Self {
            kind: self.kind,
            ir: self.ir.clone(),
            legacy: self.legacy.clone(),
            id: self.id,
        }
    }
}

impl fmt::Debug for Node {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Node")
            .field("kind", &self.kind)
            .field("has_ir", &self.ir.is_some())
            .field("legacy", &self.legacy)
            .field("legacy_id", &self.id)
            .finish()
    }
}

impl From<Box<dyn GraphTargetItem>> for Node {
    fn from(item: Box<dyn GraphTargetItem>) -> Self {
        Self::from_legacy(item)
    }
}

impl From<Node> for Box<dyn GraphTargetItem> {
    fn from(node: Node) -> Self {
        node.into_legacy()
    }
}

/// Classifies a legacy item once at the storage boundary.
fn classify_legacy(item: &dyn GraphTargetItem) -> NodeKind {
    use crate::flash::abc::avm2::model::clauses::for_each_in_avm2_item::ForEachInAvm2Item;
    use crate::flash::abc::avm2::model::clauses::for_in_avm2_item::ForInAvm2Item;
    use crate::flash::abc::avm2::model::clauses::try_avm2_item::TryAvm2Item;
    use crate::graph::mark_item::MarkItem;
    use crate::graph::model::dowhile_item::DoWhileItem;
    use crate::graph::model::for_item::ForItem;
    use crate::graph::model::goto_item::GotoItem;
    use crate::graph::model::if_item::IfItem;
    use crate::graph::model::push_item::PushItem;
    use crate::graph::model::switch_item::SwitchItem;
    use crate::graph::model::universal_loop_item::UniversalLoopItem;
    use crate::graph::model::while_item::WhileItem;

    let any = item.as_any();
    if any.downcast_ref::<IfItem>().is_some() {
        return NodeKind::If;
    }
    if any.downcast_ref::<WhileItem>().is_some() {
        return NodeKind::While;
    }
    if any.downcast_ref::<DoWhileItem>().is_some() {
        return NodeKind::DoWhile;
    }
    if any.downcast_ref::<ForItem>().is_some() {
        return NodeKind::For;
    }
    if any.downcast_ref::<SwitchItem>().is_some() {
        return NodeKind::Switch;
    }
    if any.downcast_ref::<GotoItem>().is_some() {
        return NodeKind::Goto;
    }
    if any.downcast_ref::<UniversalLoopItem>().is_some() {
        return NodeKind::UniversalLoop;
    }
    if any.downcast_ref::<ForInAvm2Item>().is_some() {
        return NodeKind::ForIn;
    }
    if any.downcast_ref::<ForEachInAvm2Item>().is_some() {
        return NodeKind::ForEachIn;
    }
    if any.downcast_ref::<TryAvm2Item>().is_some() {
        return NodeKind::Try;
    }
    if any.downcast_ref::<PushItem>().is_some() {
        return NodeKind::Push;
    }
    if any.downcast_ref::<MarkItem>().is_some() {
        return NodeKind::Mark;
    }
    NodeKind::Plain
}
