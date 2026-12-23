// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.Block` (interface): a block
//! such as a loop, if statement, or function.
//!
//! Java returns live item references; Rust returns clones
//! (`BreakItem`/`ContinueItem` are `Clone`, sub-item lists are
//! cloned boxes) — documented idiom deviation, behavior-equal for
//! the read-only collectors in `Graph`.

use crate::graph::item_arena::with_item;
use crate::graph::item_arena::{ItemId, current_arena};
use crate::graph::item_enum::GraphItem;
use crate::graph::model::break_item::BreakItem;
use crate::graph::model::continue_item::ContinueItem;

/// Block interface (Java `Block`).
pub trait Block {
    /// All sub continues (Java `getContinues()`).
    fn get_continues(&self) -> Vec<ContinueItem>;
    /// All sub breaks (Java `getBreaks()`).
    fn get_breaks(&self) -> Vec<BreakItem>;
    /// All sub blocks (Java `getSubs()`): each sub list of
    /// arena ids (cheap copy; slots shared COW-style).
    fn get_subs(&self) -> Vec<Vec<ItemId>>;

    /// Mutable sub lists (Java `getSubs()` live lists, needed by
    /// the restructuring passes that edit sub-blocks in place).
    fn get_subs_mut(&mut self) -> Vec<&mut Vec<ItemId>>;

    /// Borrowed sub lists (Java `getSubs()`), for read-only
    /// identity walks over the live tree.
    fn get_subs_ref(&self) -> Vec<&Vec<ItemId>>;
}

/// Collects continues from a command list the Java way: direct
/// `ContinueItem` children plus recursive `Block` children
/// (Java pattern repeated in While/DoWhile/For/If/Switch items).
#[must_use]
pub fn collect_continues(commands: &[ItemId]) -> Vec<ContinueItem> {
    let mut ret = Vec::new();
    let Some(arena) = current_arena() else {
        return ret;
    };
    let arena = arena.borrow();
    for id in commands {
        let item = arena.get(*id);
        if let Some(cont) = item.as_item::<ContinueItem>() {
            ret.push(cont.arena_copy());
        }
        ret.extend(block_continues_id(*id));
    }
    ret
}

/// Collects breaks likewise (Java `getBreaks` pattern).
#[must_use]
pub fn collect_breaks(commands: &[ItemId]) -> Vec<BreakItem> {
    let mut ret = Vec::new();
    let Some(arena) = current_arena() else {
        return ret;
    };
    let arena = arena.borrow();
    for id in commands {
        let item = arena.get(*id);
        if let Some(brk) = item.as_item::<BreakItem>() {
            ret.push(brk.arena_copy());
        }
        ret.extend(block_breaks_id(*id));
    }
    ret
}

/// Whether `item` is a block item (Java `instanceof Block`).
/// Concrete block types enumerated here register as they land
/// (same list as the `*_via_dyn` dispatchers below).
#[must_use]
pub fn is_block_item(item: ItemId) -> bool {
    use crate::flash::abc::avm2::model::clauses::for_each_in_avm2_item::ForEachInAvm2Item;
    use crate::flash::abc::avm2::model::clauses::for_in_avm2_item::ForInAvm2Item;
    use crate::flash::abc::avm2::model::clauses::try_avm2_item::TryAvm2Item;
    use crate::graph::model::dowhile_item::DoWhileItem;
    use crate::graph::model::for_item::ForItem;
    use crate::graph::model::goto_item::GotoItem;
    use crate::graph::model::if_item::IfItem;
    use crate::graph::model::switch_item::SwitchItem;
    use crate::graph::model::universal_loop_item::UniversalLoopItem;
    use crate::graph::model::while_item::WhileItem;
    with_item(item, |item| {
        item.as_item::<WhileItem>().is_some()
            || item.as_item::<DoWhileItem>().is_some()
            || item.as_item::<ForItem>().is_some()
            || item.as_item::<IfItem>().is_some()
            || item.as_item::<SwitchItem>().is_some()
            || item.as_item::<GotoItem>().is_some()
            || item.as_item::<UniversalLoopItem>().is_some()
            || item.as_item::<ForInAvm2Item>().is_some()
            || item.as_item::<ForEachInAvm2Item>().is_some()
            || item.as_item::<TryAvm2Item>().is_some()
    })
    .unwrap_or_default()
}

/// Dispatches `Block::get_continues` for concrete block item types
/// (Java `instanceof Block` — Rust has no trait-object downcast to
/// `Block`, so concrete types are enumerated here; new block item
/// types register in this match).
#[must_use]
pub fn block_continues_id(item: ItemId) -> Vec<ContinueItem> {
    with_item(item, block_continues_dispatch).unwrap_or_default()
}

fn block_continues_dispatch(item: &GraphItem) -> Vec<ContinueItem> {
    use crate::flash::abc::avm2::model::clauses::for_each_in_avm2_item::ForEachInAvm2Item;
    use crate::flash::abc::avm2::model::clauses::for_in_avm2_item::ForInAvm2Item;
    use crate::flash::abc::avm2::model::clauses::try_avm2_item::TryAvm2Item;
    use crate::graph::model::dowhile_item::DoWhileItem;
    use crate::graph::model::for_item::ForItem;
    use crate::graph::model::goto_item::GotoItem;
    use crate::graph::model::if_item::IfItem;
    use crate::graph::model::switch_item::SwitchItem;
    use crate::graph::model::universal_loop_item::UniversalLoopItem;
    use crate::graph::model::while_item::WhileItem;
    if let Some(block) = item.as_item::<WhileItem>() {
        return block.get_continues();
    }
    if let Some(block) = item.as_item::<DoWhileItem>() {
        return block.get_continues();
    }
    if let Some(block) = item.as_item::<ForItem>() {
        return block.get_continues();
    }
    if let Some(block) = item.as_item::<IfItem>() {
        return block.get_continues();
    }
    if let Some(block) = item.as_item::<SwitchItem>() {
        return block.get_continues();
    }
    if let Some(block) = item.as_item::<GotoItem>() {
        return block.get_continues();
    }
    if let Some(block) = item.as_item::<UniversalLoopItem>() {
        return block.get_continues();
    }
    if let Some(block) = item.as_item::<ForInAvm2Item>() {
        return block.get_continues();
    }
    if let Some(block) = item.as_item::<ForEachInAvm2Item>() {
        return block.get_continues();
    }
    if let Some(block) = item.as_item::<TryAvm2Item>() {
        return block.get_continues();
    }
    Vec::new()
}

/// Breaks counterpart of [`block_continues_id`].
#[must_use]
pub fn block_breaks_id(item: ItemId) -> Vec<BreakItem> {
    with_item(item, block_breaks_dispatch).unwrap_or_default()
}

fn block_breaks_dispatch(item: &GraphItem) -> Vec<BreakItem> {
    use crate::flash::abc::avm2::model::clauses::for_each_in_avm2_item::ForEachInAvm2Item;
    use crate::flash::abc::avm2::model::clauses::for_in_avm2_item::ForInAvm2Item;
    use crate::flash::abc::avm2::model::clauses::try_avm2_item::TryAvm2Item;
    use crate::graph::model::dowhile_item::DoWhileItem;
    use crate::graph::model::for_item::ForItem;
    use crate::graph::model::goto_item::GotoItem;
    use crate::graph::model::if_item::IfItem;
    use crate::graph::model::switch_item::SwitchItem;
    use crate::graph::model::universal_loop_item::UniversalLoopItem;
    use crate::graph::model::while_item::WhileItem;
    if let Some(block) = item.as_item::<WhileItem>() {
        return block.get_breaks();
    }
    if let Some(block) = item.as_item::<DoWhileItem>() {
        return block.get_breaks();
    }
    if let Some(block) = item.as_item::<ForItem>() {
        return block.get_breaks();
    }
    if let Some(block) = item.as_item::<IfItem>() {
        return block.get_breaks();
    }
    if let Some(block) = item.as_item::<SwitchItem>() {
        return block.get_breaks();
    }
    if let Some(block) = item.as_item::<GotoItem>() {
        return block.get_breaks();
    }
    if let Some(block) = item.as_item::<UniversalLoopItem>() {
        return block.get_breaks();
    }
    if let Some(block) = item.as_item::<ForInAvm2Item>() {
        return block.get_breaks();
    }
    if let Some(block) = item.as_item::<ForEachInAvm2Item>() {
        return block.get_breaks();
    }
    if let Some(block) = item.as_item::<TryAvm2Item>() {
        return block.get_breaks();
    }
    Vec::new()
}

/// Immutable subs of a block item (Java `instanceof Block`
/// plus `getSubs()`), dispatching over the concrete block
/// types (same enumeration as `is_block_item`); returns
/// cloned sub lists.
#[must_use]
pub fn block_subs(item: ItemId) -> Option<Vec<Vec<ItemId>>> {
    with_item(item, block_subs_dispatch).flatten()
}

fn block_subs_dispatch(item: &GraphItem) -> Option<Vec<Vec<ItemId>>> {
    use crate::flash::abc::avm2::model::clauses::for_each_in_avm2_item::ForEachInAvm2Item;
    use crate::flash::abc::avm2::model::clauses::for_in_avm2_item::ForInAvm2Item;
    use crate::flash::abc::avm2::model::clauses::try_avm2_item::TryAvm2Item;
    use crate::graph::model::dowhile_item::DoWhileItem;
    use crate::graph::model::for_item::ForItem;
    use crate::graph::model::goto_item::GotoItem;
    use crate::graph::model::if_item::IfItem;
    use crate::graph::model::switch_item::SwitchItem;
    use crate::graph::model::universal_loop_item::UniversalLoopItem;
    use crate::graph::model::while_item::WhileItem;

    if let Some(block) = item.as_item::<WhileItem>() {
        return Some(block.get_subs());
    }
    if let Some(block) = item.as_item::<DoWhileItem>() {
        return Some(block.get_subs());
    }
    if let Some(block) = item.as_item::<ForItem>() {
        return Some(block.get_subs());
    }
    if let Some(block) = item.as_item::<IfItem>() {
        return Some(block.get_subs());
    }
    if let Some(block) = item.as_item::<SwitchItem>() {
        return Some(block.get_subs());
    }
    if let Some(block) = item.as_item::<GotoItem>() {
        return Some(block.get_subs());
    }
    if let Some(block) = item.as_item::<UniversalLoopItem>() {
        return Some(block.get_subs());
    }
    if let Some(block) = item.as_item::<ForInAvm2Item>() {
        return Some(block.get_subs());
    }
    if let Some(block) = item.as_item::<ForEachInAvm2Item>() {
        return Some(block.get_subs());
    }
    if let Some(block) = item.as_item::<TryAvm2Item>() {
        return Some(block.get_subs());
    }
    None
}

/// Borrowed subs of a block item (Java `instanceof Block`
/// plus `getSubs()`); owned form (arena ids are cheap copies,
/// slots shared), delegating to [`block_subs`].
#[must_use]
pub fn block_subs_ref(item: ItemId) -> Option<Vec<Vec<ItemId>>> {
    block_subs(item)
}

/// Mutable subs of a boxed block item (Java `instanceof Block`
/// plus `getSubs()`), dispatching over the concrete block types
/// (same enumeration as `is_block_item`).
pub fn with_block_subs_mut<R>(
    item: &mut GraphItem,
    f: impl FnOnce(&mut Vec<&mut Vec<ItemId>>) -> R,
) -> Option<R> {
    block_subs_mut_dispatch(item).map(|mut subs| f(&mut subs))
}

fn block_subs_mut_dispatch(item: &mut GraphItem) -> Option<Vec<&mut Vec<ItemId>>> {
    if matches!(
        item,
        GraphItem::WhileItem(_)
            | GraphItem::DoWhileItem(_)
            | GraphItem::ForItem(_)
            | GraphItem::IfItem(_)
            | GraphItem::SwitchItem(_)
    ) {
        block_subs_mut_dispatch_a(item)
    } else {
        block_subs_mut_dispatch_b(item)
    }
}

fn block_subs_mut_dispatch_a(item: &mut GraphItem) -> Option<Vec<&mut Vec<ItemId>>> {
    use crate::graph::model::dowhile_item::DoWhileItem;
    use crate::graph::model::for_item::ForItem;
    use crate::graph::model::if_item::IfItem;
    use crate::graph::model::switch_item::SwitchItem;
    use crate::graph::model::while_item::WhileItem;

    if matches!(item, GraphItem::WhileItem(_)) {
        return item.downcast_mut::<WhileItem>().map(Block::get_subs_mut);
    }
    if matches!(item, GraphItem::DoWhileItem(_)) {
        return item.downcast_mut::<DoWhileItem>().map(Block::get_subs_mut);
    }
    if matches!(item, GraphItem::ForItem(_)) {
        return item.downcast_mut::<ForItem>().map(Block::get_subs_mut);
    }
    if matches!(item, GraphItem::IfItem(_)) {
        return item.downcast_mut::<IfItem>().map(Block::get_subs_mut);
    }
    if matches!(item, GraphItem::SwitchItem(_)) {
        return item.downcast_mut::<SwitchItem>().map(Block::get_subs_mut);
    }
    None
}

fn block_subs_mut_dispatch_b(item: &mut GraphItem) -> Option<Vec<&mut Vec<ItemId>>> {
    use crate::flash::abc::avm2::model::clauses::for_each_in_avm2_item::ForEachInAvm2Item;
    use crate::flash::abc::avm2::model::clauses::for_in_avm2_item::ForInAvm2Item;
    use crate::flash::abc::avm2::model::clauses::try_avm2_item::TryAvm2Item;
    use crate::graph::model::goto_item::GotoItem;
    use crate::graph::model::universal_loop_item::UniversalLoopItem;

    if matches!(item, GraphItem::GotoItem(_)) {
        return item.downcast_mut::<GotoItem>().map(Block::get_subs_mut);
    }
    if matches!(item, GraphItem::UniversalLoopItem(_)) {
        return item
            .downcast_mut::<UniversalLoopItem>()
            .map(Block::get_subs_mut);
    }
    if matches!(item, GraphItem::ForInAvm2Item(_)) {
        return item
            .downcast_mut::<ForInAvm2Item>()
            .map(Block::get_subs_mut);
    }
    if matches!(item, GraphItem::ForEachInAvm2Item(_)) {
        return item
            .downcast_mut::<ForEachInAvm2Item>()
            .map(Block::get_subs_mut);
    }
    if matches!(item, GraphItem::TryAvm2Item(_)) {
        return item.downcast_mut::<TryAvm2Item>().map(Block::get_subs_mut);
    }
    None
}
