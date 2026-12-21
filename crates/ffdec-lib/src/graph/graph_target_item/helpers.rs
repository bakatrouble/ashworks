// SPDX-License-Identifier: LGPL-3.0-or-later
//! Helper functions of `GraphTargetItem` (split of
//! `GraphTargetItem.java` at the free-function seam):
//! `simplifySomething`, `objectsValueEquals`, `appendCommands` /
//! `appendBlock`, `toStringSemicoloned`.

use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::item_arena::ItemId;

/// Java `GraphTargetItem.objectsValueEquals` for two items
/// (null handling at call sites via `Option`).
/// Rc-pair form of [`objects_value_equals`] for callers
/// holding slot handles without ids.
#[must_use]
pub fn objects_value_equals_rc(
    a: &crate::graph::item_arena::ItemRc,
    b: &crate::graph::item_arena::ItemRc,
) -> bool {
    (**a).value_equals(b)
}

#[must_use]
pub fn objects_value_equals(a: ItemId, b: ItemId) -> bool {
    crate::graph::item_arena::with_item(a, |item| {
        item.value_equals(&crate::graph::unit_arena::must_rc(b))
    })
    .unwrap_or_default()
}

/// Whether two item references denote the same object
/// (Java `==`): data-pointer compare (see the AVM2
/// identity-walk note on fat pointers).
#[must_use]
pub fn same_item_object(a: &dyn GraphTargetItem, b: &dyn GraphTargetItem) -> bool {
    std::ptr::from_ref(a).cast::<()>() == std::ptr::from_ref(b).cast::<()>()
}

/// Java `GraphTargetItem.checkDup`.
pub fn check_dup(
    stack: &mut crate::graph::translate_stack::TranslateStack,
    output: &mut Vec<ItemId>,
    dup_source: &dyn GraphTargetItem,
    dup: &dyn GraphTargetItem,
) {
    use crate::graph::model::duplicate_item::DuplicateItem;
    use crate::graph::model::duplicate_source_item::DuplicateSourceItem;
    use crate::graph::model::set_temporary_item::SetTemporaryItem;

    if output.is_empty() {
        return;
    }
    let Some(arena) = crate::graph::item_arena::current_arena() else {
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
    let dup_source = not_coerced_no_dup_ref(dup_source);
    let Some(ds) = dup_source.as_any().downcast_ref::<DuplicateSourceItem>() else {
        return;
    };
    let dup = not_coerced_no_dup_ref(dup);
    let Some(d) = dup.as_any().downcast_ref::<DuplicateItem>() else {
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
    item1: &dyn GraphTargetItem,
    item2: &dyn GraphTargetItem,
    output: &mut Vec<ItemId>,
    stack: &mut crate::graph::translate_stack::TranslateStack,
) -> i32 {
    use crate::graph::model::duplicate_item::DuplicateItem;
    use crate::graph::model::duplicate_source_item::DuplicateSourceItem;
    use crate::graph::model::has_temp_index::temp_index_of;
    use crate::graph::model::set_temporary_item::SetTemporaryItem;

    if same_item_object(item1, item2) {
        return -1;
    }
    let pair = (
        item1
            .as_any()
            .downcast_ref::<DuplicateSourceItem>()
            .is_some()
            && item2.as_any().downcast_ref::<DuplicateItem>().is_some(),
        item1.as_any().downcast_ref::<DuplicateItem>().is_some()
            && item2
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
        crate::graph::item_arena::current_arena().is_some_and(|arena| {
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
    visitor: &'a mut dyn crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface,
    visited: std::collections::HashSet<usize, crate::graph::fast_hasher::FastBuildHasher>,
}

impl crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface
    for RecursiveRec<'_>
{
    fn visit(&mut self, item: crate::graph::item_arena::ItemId) -> bool {
        let key = item.0 as usize;
        if self.visited.insert(key) && self.visitor.visit(item) {
            crate::graph::unit_arena::must_rc(item).visit_children(self);
        }
        true
    }
}

/// Java final `visitRecursively`: `this` itself is not offered to
/// the visitor (only descendants, via `visit`); an item is
/// recursed into only when the visitor returns true.
pub fn visit_recursively<T: GraphTargetItem + ?Sized>(
    item: &T,
    visitor: &mut dyn crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface,
) {
    let mut rec = RecursiveRec {
        visitor,
        visited: crate::graph::fast_hasher::fast_hash_set(),
    };
    item.visit_children(&mut rec);
}

/// Visitor adapter for `visit_recursively_no_block` (Java
/// anonymous visitor maintaining the parent stack there).
struct NoBlockRec<'a> {
    visitor: &'a mut dyn crate::graph::graph_target_recursive_visitor_interface::GraphTargetRecursiveVisitorInterface,
    visited: std::collections::HashSet<usize, crate::graph::fast_hasher::FastBuildHasher>,
    stack: Vec<crate::graph::item_arena::ItemId>,
    uses_parent_stack: bool,
}

impl crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface for NoBlockRec<'_> {
    fn visit(&mut self, item: crate::graph::item_arena::ItemId) -> bool {
        let key = item.0 as usize;
        if self.visited.insert(key) {
            if self.uses_parent_stack {
                self.visitor.visit(item, &self.stack);
                self.stack.push(item);
                crate::graph::unit_arena::must_rc(item).visit_children_no_block(self);
                self.stack.pop();
            } else {
                self.visitor.visit(item, &[]);
                crate::graph::unit_arena::must_rc(item).visit_children_no_block(self);
            }
        }
        true
    }
}

/// Java final `visitRecursivelyNoBlock`: parent stack starts as
/// `[this]` (here a clone of it; Java holds the live item) and
/// tracks the current ancestor chain.
pub fn visit_recursively_no_block(
    item: crate::graph::item_arena::ItemId,
    visitor: &mut dyn crate::graph::graph_target_recursive_visitor_interface::GraphTargetRecursiveVisitorInterface,
) {
    let uses_parent_stack = visitor.uses_parent_stack();
    let mut rec = NoBlockRec {
        visitor,
        visited: crate::graph::fast_hasher::fast_hash_set(),
        stack: if uses_parent_stack {
            vec![item]
        } else {
            Vec::new()
        },
        uses_parent_stack,
    };
    crate::graph::unit_arena::must_rc(item).visit_children_no_block(&mut rec);
}

/// Java `getAllSubItems`: every item `visit` reaches, clones
/// collected in visit order (duplicates kept, as Java's list).
pub fn get_all_sub_items<T: GraphTargetItem + ?Sized>(
    item: &T,
) -> Vec<crate::graph::item_arena::ItemId> {
    struct Collect(Vec<crate::graph::item_arena::ItemId>);
    impl crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface for Collect {
        fn visit(&mut self, visited: crate::graph::item_arena::ItemId) -> bool {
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
pub fn get_all_sub_items_recursively<T: GraphTargetItem + ?Sized>(
    item: &T,
) -> Vec<crate::graph::item_arena::ItemId> {
    struct Collect(Vec<crate::graph::item_arena::ItemId>);
    impl crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface for Collect {
        fn visit(&mut self, visited: crate::graph::item_arena::ItemId) -> bool {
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
    Item(&'a dyn GraphTargetItem),
    /// Single source item.
    Source(crate::graph::item_arena::SourceId),
    /// List of target items.
    Items(&'a [Box<dyn GraphTargetItem>]),
    /// List of source items.
    Sources(&'a [crate::graph::item_arena::SourceId]),
}

/// Java static `GraphTargetItem.toSourceMerge`.
pub fn to_source_merge(
    local_data: &mut crate::flash::source_generator_local_data::SourceGeneratorLocalData,
    generator: &mut dyn crate::graph::source_generator::SourceGenerator,
    inputs: &[ToSourceInput<'_>],
) -> Result<
    Vec<crate::graph::item_arena::SourceId>,
    crate::graph::compilation_exception::CompilationException,
> {
    let mut ret: Vec<crate::graph::item_arena::SourceId> = Vec::new();
    for input in inputs {
        match input {
            ToSourceInput::Item(item) => {
                ret.extend(item.to_source(local_data, generator)?);
            }
            ToSourceInput::Source(source) => {
                ret.push(*source);
            }
            ToSourceInput::Items(items) => {
                for item in *items {
                    ret.extend(item.to_source(local_data, generator)?);
                }
            }
            ToSourceInput::Sources(sources) => {
                ret.extend(sources.iter().copied());
            }
        }
    }
    Ok(ret)
}

/// Borrowed view of `getNotCoercedNoDup` for read-only
/// inspections: Java returns `this`/the wrapped
/// value by reference, while the owned form deep-clones
/// container subtrees per call. Mirrors the owned
/// overrides: only `PushItem` unwraps (to its value,
/// recursively); the remaining overriders return `this`.
/// Free function over `&dyn` because trait defaults
/// cannot unsized-cast `self` (see `as_any_mut` note).
#[must_use]
pub fn not_coerced_no_dup_ref(item: &dyn GraphTargetItem) -> crate::graph::item_arena::ItemRc {
    use crate::graph::model::push_item::PushItem;
    if let Some(push) = item.as_any().downcast_ref::<PushItem>()
        && let Some(value) = push.value().and_then(crate::graph::item_arena::item_rc)
    {
        return not_coerced_no_dup_ref(&**value);
    }
    std::rc::Rc::new(item.clone_box())
}

/// Id form of [`not_coerced_no_dup_ref`] (PushItem unwraps
/// to its value id, recursively; no clone).
#[must_use]
pub fn not_coerced_no_dup_id(
    item: crate::graph::item_arena::ItemId,
) -> crate::graph::item_arena::ItemId {
    use crate::graph::model::push_item::PushItem;

    let rc = crate::graph::unit_arena::must_rc(item);
    if let Some(push) = rc.as_any().downcast_ref::<PushItem>()
        && let Some(value) = push.value()
    {
        return not_coerced_no_dup_id(value);
    }
    item
}
