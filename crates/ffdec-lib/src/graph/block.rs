// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.Block` (interface): a block
//! such as a loop, if statement, or function.
//!
//! Java returns live item references; Rust returns clones
//! (`BreakItem`/`ContinueItem` are `Clone`, sub-item lists are
//! cloned boxes) — documented idiom deviation, behavior-equal for
//! the read-only collectors in `Graph`.

use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::graph_target_item::target_base::ItemClass;
use crate::graph::model::break_item::BreakItem;
use crate::graph::model::continue_item::ContinueItem;

/// Block interface (Java `Block`).
pub trait Block {
    /// All sub continues (Java `getContinues()`).
    fn get_continues(&self) -> Vec<ContinueItem>;
    /// All sub breaks (Java `getBreaks()`).
    fn get_breaks(&self) -> Vec<BreakItem>;
    /// All sub blocks (Java `getSubs()`): each sub list cloned.
    fn get_subs(&self) -> Vec<Vec<Box<dyn GraphTargetItem>>>;

    /// Mutable sub lists (Java `getSubs()` live lists, needed by
    /// the restructuring passes that edit sub-blocks in place).
    fn get_subs_mut(&mut self) -> Vec<&mut Vec<Box<dyn GraphTargetItem>>>;

    /// Borrowed sub lists (Java `getSubs()`), for read-only
    /// identity walks over the live tree.
    fn get_subs_ref(&self) -> Vec<&Vec<Box<dyn GraphTargetItem>>>;
}

/// Collects continues from a command list the Java way: direct
/// `ContinueItem` children plus recursive `Block` children
/// (Java pattern repeated in While/DoWhile/For/If/Switch items).
#[must_use]
pub fn collect_continues(commands: &[Box<dyn GraphTargetItem>]) -> Vec<ContinueItem> {
    let mut ret = Vec::new();
    for item in commands {
        if let Some(cont) = item.as_any().downcast_ref::<ContinueItem>() {
            ret.push(cont.clone());
        }
        ret.extend(block_continues_via_dyn(item.as_ref()));
    }
    ret
}

/// Collects breaks likewise (Java `getBreaks` pattern).
#[must_use]
pub fn collect_breaks(commands: &[Box<dyn GraphTargetItem>]) -> Vec<BreakItem> {
    let mut ret = Vec::new();
    for item in commands {
        if let Some(brk) = item.as_any().downcast_ref::<BreakItem>() {
            ret.push(brk.clone());
        }
        ret.extend(block_breaks_via_dyn(item.as_ref()));
    }
    ret
}

/// Whether `item` is a block item (Java `instanceof Block`).
/// Concrete block types enumerated here register as they land
/// (same list as the `*_via_dyn` dispatchers below).
/// Output-scan classification of an item, cached on its base
/// (computed once per item; see `TargetBase::item_class`).
#[must_use]
pub fn item_class(item: &dyn GraphTargetItem) -> ItemClass {
    let cell = &item.base().item_class;
    let cached = cell.get();
    if cached != ItemClass::Unknown {
        return cached;
    }
    let class = if is_block_type(item) {
        ItemClass::Block
    } else if item
        .as_any()
        .downcast_ref::<crate::graph::model::push_item::PushItem>()
        .is_some()
    {
        ItemClass::Push
    } else {
        ItemClass::Plain
    };
    cell.set(class);
    class
}

/// Whether `item` is a block item (Java `instanceof Block`),
/// via the cached [`item_class`].
pub fn is_block_item(item: &dyn GraphTargetItem) -> bool {
    item_class(item) == ItemClass::Block
}

/// Uncached block-type check behind [`item_class`].
fn is_block_type(item: &dyn GraphTargetItem) -> bool {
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
    item.as_any().downcast_ref::<WhileItem>().is_some()
        || item.as_any().downcast_ref::<DoWhileItem>().is_some()
        || item.as_any().downcast_ref::<ForItem>().is_some()
        || item.as_any().downcast_ref::<IfItem>().is_some()
        || item.as_any().downcast_ref::<SwitchItem>().is_some()
        || item.as_any().downcast_ref::<GotoItem>().is_some()
        || item.as_any().downcast_ref::<UniversalLoopItem>().is_some()
        || item.as_any().downcast_ref::<ForInAvm2Item>().is_some()
        || item.as_any().downcast_ref::<ForEachInAvm2Item>().is_some()
        || item.as_any().downcast_ref::<TryAvm2Item>().is_some()
}

/// Dispatches `Block::get_continues` for concrete block item types
/// (Java `instanceof Block` — Rust has no trait-object downcast to
/// `Block`, so concrete types are enumerated here; new block item
/// types register in this match).
pub fn block_continues_via_dyn(item: &dyn GraphTargetItem) -> Vec<ContinueItem> {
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
    if let Some(block) = item.as_any().downcast_ref::<WhileItem>() {
        return block.get_continues();
    }
    if let Some(block) = item.as_any().downcast_ref::<DoWhileItem>() {
        return block.get_continues();
    }
    if let Some(block) = item.as_any().downcast_ref::<ForItem>() {
        return block.get_continues();
    }
    if let Some(block) = item.as_any().downcast_ref::<IfItem>() {
        return block.get_continues();
    }
    if let Some(block) = item.as_any().downcast_ref::<SwitchItem>() {
        return block.get_continues();
    }
    if let Some(block) = item.as_any().downcast_ref::<GotoItem>() {
        return block.get_continues();
    }
    if let Some(block) = item.as_any().downcast_ref::<UniversalLoopItem>() {
        return block.get_continues();
    }
    if let Some(block) = item.as_any().downcast_ref::<ForInAvm2Item>() {
        return block.get_continues();
    }
    if let Some(block) = item.as_any().downcast_ref::<ForEachInAvm2Item>() {
        return block.get_continues();
    }
    if let Some(block) = item.as_any().downcast_ref::<TryAvm2Item>() {
        return block.get_continues();
    }
    Vec::new()
}

/// Breaks counterpart of [`block_continues_via_dyn`].
pub fn block_breaks_via_dyn(item: &dyn GraphTargetItem) -> Vec<BreakItem> {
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
    if let Some(block) = item.as_any().downcast_ref::<WhileItem>() {
        return block.get_breaks();
    }
    if let Some(block) = item.as_any().downcast_ref::<DoWhileItem>() {
        return block.get_breaks();
    }
    if let Some(block) = item.as_any().downcast_ref::<ForItem>() {
        return block.get_breaks();
    }
    if let Some(block) = item.as_any().downcast_ref::<IfItem>() {
        return block.get_breaks();
    }
    if let Some(block) = item.as_any().downcast_ref::<SwitchItem>() {
        return block.get_breaks();
    }
    if let Some(block) = item.as_any().downcast_ref::<GotoItem>() {
        return block.get_breaks();
    }
    if let Some(block) = item.as_any().downcast_ref::<UniversalLoopItem>() {
        return block.get_breaks();
    }
    if let Some(block) = item.as_any().downcast_ref::<ForInAvm2Item>() {
        return block.get_breaks();
    }
    if let Some(block) = item.as_any().downcast_ref::<ForEachInAvm2Item>() {
        return block.get_breaks();
    }
    if let Some(block) = item.as_any().downcast_ref::<TryAvm2Item>() {
        return block.get_breaks();
    }
    Vec::new()
}

/// Immutable subs of a block item (Java `instanceof Block`
/// plus `getSubs()`), dispatching over the concrete block
/// types (same enumeration as `is_block_item`); returns
/// cloned sub lists.
pub fn block_subs(item: &dyn GraphTargetItem) -> Option<Vec<Vec<Box<dyn GraphTargetItem>>>> {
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

    if let Some(block) = item.as_any().downcast_ref::<WhileItem>() {
        return Some(block.get_subs());
    }
    if let Some(block) = item.as_any().downcast_ref::<DoWhileItem>() {
        return Some(block.get_subs());
    }
    if let Some(block) = item.as_any().downcast_ref::<ForItem>() {
        return Some(block.get_subs());
    }
    if let Some(block) = item.as_any().downcast_ref::<IfItem>() {
        return Some(block.get_subs());
    }
    if let Some(block) = item.as_any().downcast_ref::<SwitchItem>() {
        return Some(block.get_subs());
    }
    if let Some(block) = item.as_any().downcast_ref::<GotoItem>() {
        return Some(block.get_subs());
    }
    if let Some(block) = item.as_any().downcast_ref::<UniversalLoopItem>() {
        return Some(block.get_subs());
    }
    if let Some(block) = item.as_any().downcast_ref::<ForInAvm2Item>() {
        return Some(block.get_subs());
    }
    if let Some(block) = item.as_any().downcast_ref::<ForEachInAvm2Item>() {
        return Some(block.get_subs());
    }
    if let Some(block) = item.as_any().downcast_ref::<TryAvm2Item>() {
        return Some(block.get_subs());
    }
    None
}

/// Borrowed subs of a block item (Java `instanceof Block`
/// plus `getSubs()`), dispatching over the concrete block
/// types (same enumeration as `is_block_item`).
pub fn block_subs_ref(item: &dyn GraphTargetItem) -> Option<Vec<&Vec<Box<dyn GraphTargetItem>>>> {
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

    if let Some(block) = item.as_any().downcast_ref::<WhileItem>() {
        return Some(block.get_subs_ref());
    }
    if let Some(block) = item.as_any().downcast_ref::<DoWhileItem>() {
        return Some(block.get_subs_ref());
    }
    if let Some(block) = item.as_any().downcast_ref::<ForItem>() {
        return Some(block.get_subs_ref());
    }
    if let Some(block) = item.as_any().downcast_ref::<IfItem>() {
        return Some(block.get_subs_ref());
    }
    if let Some(block) = item.as_any().downcast_ref::<SwitchItem>() {
        return Some(block.get_subs_ref());
    }
    if let Some(block) = item.as_any().downcast_ref::<GotoItem>() {
        return Some(block.get_subs_ref());
    }
    if let Some(block) = item.as_any().downcast_ref::<UniversalLoopItem>() {
        return Some(block.get_subs_ref());
    }
    if let Some(block) = item.as_any().downcast_ref::<ForInAvm2Item>() {
        return Some(block.get_subs_ref());
    }
    if let Some(block) = item.as_any().downcast_ref::<ForEachInAvm2Item>() {
        return Some(block.get_subs_ref());
    }
    if let Some(block) = item.as_any().downcast_ref::<TryAvm2Item>() {
        return Some(block.get_subs_ref());
    }
    None
}

/// Mutable subs of a boxed block item (Java `instanceof Block`
/// plus `getSubs()`), dispatching over the concrete block types
/// (same enumeration as `is_block_item`). Dispatches on
/// `TypeId` first so each arm performs a single mutable
/// downcast borrow (sequential if-let downcasts trip NLL).
pub fn block_subs_mut(
    item: &mut Box<dyn GraphTargetItem>,
) -> Option<Vec<&mut Vec<Box<dyn GraphTargetItem>>>> {
    use std::any::TypeId;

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

    let type_id = item.as_any().type_id();
    if type_id == TypeId::of::<WhileItem>() {
        return item
            .as_any_mut()
            .downcast_mut::<WhileItem>()
            .map(Block::get_subs_mut);
    }
    if type_id == TypeId::of::<DoWhileItem>() {
        return item
            .as_any_mut()
            .downcast_mut::<DoWhileItem>()
            .map(Block::get_subs_mut);
    }
    if type_id == TypeId::of::<ForItem>() {
        return item
            .as_any_mut()
            .downcast_mut::<ForItem>()
            .map(Block::get_subs_mut);
    }
    if type_id == TypeId::of::<IfItem>() {
        return item
            .as_any_mut()
            .downcast_mut::<IfItem>()
            .map(Block::get_subs_mut);
    }
    if type_id == TypeId::of::<SwitchItem>() {
        return item
            .as_any_mut()
            .downcast_mut::<SwitchItem>()
            .map(Block::get_subs_mut);
    }
    if type_id == TypeId::of::<GotoItem>() {
        return item
            .as_any_mut()
            .downcast_mut::<GotoItem>()
            .map(Block::get_subs_mut);
    }
    if type_id == TypeId::of::<UniversalLoopItem>() {
        return item
            .as_any_mut()
            .downcast_mut::<UniversalLoopItem>()
            .map(Block::get_subs_mut);
    }
    if type_id == TypeId::of::<ForInAvm2Item>() {
        return item
            .as_any_mut()
            .downcast_mut::<ForInAvm2Item>()
            .map(Block::get_subs_mut);
    }
    if type_id == TypeId::of::<ForEachInAvm2Item>() {
        return item
            .as_any_mut()
            .downcast_mut::<ForEachInAvm2Item>()
            .map(Block::get_subs_mut);
    }
    if type_id == TypeId::of::<TryAvm2Item>() {
        return item
            .as_any_mut()
            .downcast_mut::<TryAvm2Item>()
            .map(Block::get_subs_mut);
    }
    None
}
