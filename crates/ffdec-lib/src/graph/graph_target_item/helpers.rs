// SPDX-License-Identifier: LGPL-3.0-or-later
//! Helper functions of `GraphTargetItem` (split of
//! `GraphTargetItem.java` at the free-function seam):
//! `simplifySomething`, `objectsValueEquals`, `appendCommands` /
//! `appendBlock`, `toStringSemicoloned`.

use crate::flash::source_generator_local_data::SourceGeneratorLocalData;
use crate::graph::compilation_exception::CompilationException;
use crate::graph::fast_hasher::FastBuildHasher;
use crate::graph::fast_hasher::fast_hash_set;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::graph_target_recursive_visitor_interface::GraphTargetRecursiveVisitorInterface;
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::ItemRc;
use crate::graph::item_arena::SourceId;
use crate::graph::item_arena::current_arena;
use crate::graph::item_arena::with_item;
use crate::graph::source_generator::SourceGenerator;
use crate::graph::translate_stack::TranslateStack;
use crate::graph::unit_arena::must_rc;
use crate::numconv::wrap_usize_u32;

/// Java `GraphTargetItem.objectsValueEquals` for two items
/// (null handling at call sites via `Option`).
/// Rc-pair form of [`objects_value_equals`] for callers
/// holding slot handles without ids.
#[must_use]
pub fn objects_value_equals_rc(a: &ItemRc, b: &ItemRc) -> bool {
    (**a).value_equals(b)
}

#[must_use]
pub fn objects_value_equals(a: ItemId, b: ItemId) -> bool {
    with_item(a, |item| item.value_equals(&must_rc(b))).unwrap_or_default()
}

/// Java `GraphTargetItem.checkDup`.
pub fn check_dup(
    stack: &mut TranslateStack,
    output: &mut Vec<ItemId>,
    dup_source: ItemId,
    dup: ItemId,
) {
    use crate::graph::model::duplicate_item::DuplicateItem;
    use crate::graph::model::duplicate_source_item::DuplicateSourceItem;
    use crate::graph::model::set_temporary_item::SetTemporaryItem;

    if output.is_empty() {
        return;
    }
    let Some(arena) = current_arena() else {
        return;
    };
    let last_is_set_temp = output.last().is_some_and(|id| {
        arena
            .borrow()
            .get(*id)
            .as_any()
            .downcast_ref::<SetTemporaryItem>()
            .is_some()
    });
    if !last_is_set_temp {
        return;
    }
    let dup_source = not_coerced_no_dup_id(dup_source);
    let dup_source_rc = must_rc(dup_source);
    let Some(ds) = dup_source_rc.as_any().downcast_ref::<DuplicateSourceItem>() else {
        return;
    };
    let dup = not_coerced_no_dup_id(dup);
    let dup_rc = must_rc(dup);
    let Some(d) = dup_rc.as_any().downcast_ref::<DuplicateItem>() else {
        return;
    };
    let st_temp = output.last().and_then(|id| {
        arena
            .borrow()
            .get(*id)
            .as_any()
            .downcast_ref::<SetTemporaryItem>()
            .map(|st| st.temp_index)
    });
    if ds.temp_index != d.temp_index || Some(d.temp_index) != st_temp {
        return;
    }
    output.pop();
    stack.move_to_stack(output);
}

/// Java `GraphTargetItem.checkDup2`: `-2` no duplicate,
/// `-1` identical items, otherwise the temp index.
pub fn check_dup2(
    item1: ItemId,
    item2: ItemId,
    output: &mut Vec<ItemId>,
    stack: &mut TranslateStack,
) -> i32 {
    use crate::graph::model::duplicate_item::DuplicateItem;
    use crate::graph::model::duplicate_source_item::DuplicateSourceItem;
    use crate::graph::model::has_temp_index::temp_index_of;
    use crate::graph::model::set_temporary_item::SetTemporaryItem;

    if item1 == item2 {
        return -1;
    }
    let item1_rc = must_rc(item1);
    let item2_rc = must_rc(item2);
    let pair = (
        item1_rc
            .as_any()
            .downcast_ref::<DuplicateSourceItem>()
            .is_some()
            && item2_rc.as_any().downcast_ref::<DuplicateItem>().is_some(),
        item1_rc.as_any().downcast_ref::<DuplicateItem>().is_some()
            && item2_rc
                .as_any()
                .downcast_ref::<DuplicateSourceItem>()
                .is_some(),
    );
    if !pair.0 && !pair.1 {
        return -2;
    }
    let Some(temp) = temp_index_of(item1) else {
        return -2;
    };
    if temp_index_of(item2) != Some(temp) {
        return -2;
    }
    let st_matches = output.last().is_some_and(|id| {
        current_arena().is_some_and(|arena| {
            arena
                .borrow()
                .get(*id)
                .as_any()
                .downcast_ref::<SetTemporaryItem>()
                .is_some_and(|st| st.temp_index == temp)
        })
    });
    if st_matches {
        output.pop();
        stack.move_to_stack(output);
    }
    temp
}

/// Visitor adapter for `visit_recursively` (Java anonymous
/// `AbstractGraphTargetVisitor` in `visitRecursively`).
struct RecursiveRec<'a> {
    visitor: &'a mut dyn GraphTargetVisitorInterface,
    visited: std::collections::HashSet<usize, FastBuildHasher>,
}

impl GraphTargetVisitorInterface for RecursiveRec<'_> {
    fn visit(&mut self, item: ItemId) -> bool {
        let key = wrap_usize_u32(item.0);
        if self.visited.insert(key) && self.visitor.visit(item) {
            must_rc(item).visit_children(self);
        }
        true
    }
}

/// Java final `visitRecursively`: `this` itself is not offered to
/// the visitor (only descendants, via `visit`); an item is
/// recursed into only when the visitor returns true.
pub fn visit_recursively<T: GraphTargetItem + ?Sized>(
    item: &T,
    visitor: &mut dyn GraphTargetVisitorInterface,
) {
    let mut rec = RecursiveRec {
        visitor,
        visited: fast_hash_set(),
    };
    item.visit_children(&mut rec);
}

/// Visitor adapter for `visit_recursively_no_block` (Java
/// anonymous visitor maintaining the parent stack there).
struct NoBlockRec<'a> {
    visitor: &'a mut dyn GraphTargetRecursiveVisitorInterface,
    visited: std::collections::HashSet<usize, FastBuildHasher>,
    stack: Vec<ItemId>,
    uses_parent_stack: bool,
}

impl GraphTargetVisitorInterface for NoBlockRec<'_> {
    fn visit(&mut self, item: ItemId) -> bool {
        let key = wrap_usize_u32(item.0);
        if self.visited.insert(key) {
            if self.uses_parent_stack {
                self.visitor.visit(item, &self.stack);
                self.stack.push(item);
                must_rc(item).visit_children_no_block(self);
                self.stack.pop();
            } else {
                self.visitor.visit(item, &[]);
                must_rc(item).visit_children_no_block(self);
            }
        }
        true
    }
}

/// Java final `visitRecursivelyNoBlock`: parent stack starts as
/// `[this]` (here a clone of it; Java holds the live item) and
/// tracks the current ancestor chain.
pub fn visit_recursively_no_block(
    item: ItemId,
    visitor: &mut dyn GraphTargetRecursiveVisitorInterface,
) {
    let uses_parent_stack = visitor.uses_parent_stack();
    let mut rec = NoBlockRec {
        visitor,
        visited: fast_hash_set(),
        stack: if uses_parent_stack {
            vec![item]
        } else {
            Vec::new()
        },
        uses_parent_stack,
    };
    must_rc(item).visit_children_no_block(&mut rec);
}

/// Java `getAllSubItems`: every item `visit` reaches, clones
/// collected in visit order (duplicates kept, as Java's list).
pub fn get_all_sub_items<T: GraphTargetItem + ?Sized>(item: &T) -> Vec<ItemId> {
    struct Collect(Vec<ItemId>);
    impl GraphTargetVisitorInterface for Collect {
        fn visit(&mut self, visited: ItemId) -> bool {
            self.0.push(visited);
            true
        }
    }
    let mut collect = Collect(Vec::new());
    item.visit_children(&mut collect);
    collect.0
}

/// Java `getAllSubItemsRecursively`: identity-deduplicated
/// descendants in first-visit order (Java `Set`).
pub fn get_all_sub_items_recursively<T: GraphTargetItem + ?Sized>(item: &T) -> Vec<ItemId> {
    struct Collect(Vec<ItemId>);
    impl GraphTargetVisitorInterface for Collect {
        fn visit(&mut self, visited: ItemId) -> bool {
            self.0.push(visited);
            true
        }
    }
    let mut collect = Collect(Vec::new());
    visit_recursively(item, &mut collect);
    collect.0
}

/// One merge input for `to_source_merge` (Java `Object... tar`
/// adapter: a target item, a source item, or a homogeneous list
/// of either — Java also admits mixed lists; split those at the
/// call site).
pub enum ToSourceInput<'a> {
    /// Single target item.
    Item(ItemId),
    /// Single source item.
    Source(SourceId),
    /// List of target items.
    Items(&'a [ItemId]),
    /// List of source items.
    Sources(&'a [SourceId]),
}

/// Java static `GraphTargetItem.toSourceMerge`.
pub fn to_source_merge(
    local_data: &mut SourceGeneratorLocalData,
    generator: &mut dyn SourceGenerator,
    inputs: &[ToSourceInput<'_>],
) -> Result<Vec<SourceId>, CompilationException> {
    let mut ret: Vec<SourceId> = Vec::new();
    for input in inputs {
        match input {
            ToSourceInput::Item(item_id) => {
                let item_rc = must_rc(*item_id);
                ret.extend(item_rc.to_source(local_data, generator)?);
            }
            ToSourceInput::Source(source) => {
                ret.push(*source);
            }
            ToSourceInput::Items(items) => {
                for item_id in *items {
                    let item_rc = must_rc(*item_id);
                    ret.extend(item_rc.to_source(local_data, generator)?);
                }
            }
            ToSourceInput::Sources(sources) => {
                ret.extend(sources.iter().copied());
            }
        }
    }
    Ok(ret)
}

/// Id form of the not-coerced-no-dup read view (PushItem
/// unwraps to its value id, recursively; no clone).
#[must_use]
pub fn not_coerced_no_dup_id(item: ItemId) -> ItemId {
    use crate::graph::model::push_item::PushItem;

    let rc = must_rc(item);
    if let Some(push) = rc.as_any().downcast_ref::<PushItem>()
        && let Some(value) = push.value()
    {
        return not_coerced_no_dup_id(value);
    }
    item
}
