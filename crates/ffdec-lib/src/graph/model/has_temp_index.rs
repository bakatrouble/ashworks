// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model.HasTempIndex`.

/// Item carrying a temporary index (Java `HasTempIndex`).
pub trait HasTempIndex {
    /// Temporary index (Java `getTempIndex()`).
    fn get_temp_index(&self) -> i32;
}

use crate::graph::graph_target_item::GraphTargetItem;

/// Temp index of an item implementing `HasTempIndex`, if any
/// (Java `instanceof HasTempIndex` checks in the temp items).
#[must_use]
pub fn temp_index_of(item_id: crate::graph::item_arena::ItemId) -> Option<i32> {
    crate::graph::item_arena::with_item(item_id, |item| temp_index_of_inner(item)).flatten()
}

fn temp_index_of_inner<T: GraphTargetItem + ?Sized>(item: &T) -> Option<i32> {
    use crate::graph::model::duplicate_item::DuplicateItem;
    use crate::graph::model::duplicate_source_item::DuplicateSourceItem;
    use crate::graph::model::set_temporary_item::SetTemporaryItem;
    use crate::graph::model::temporary_item::TemporaryItem;
    if let Some(item) = item.as_any().downcast_ref::<DuplicateItem>() {
        return Some(item.get_temp_index());
    }
    if let Some(item) = item.as_any().downcast_ref::<DuplicateSourceItem>() {
        return Some(item.get_temp_index());
    }
    if let Some(item) = item.as_any().downcast_ref::<SetTemporaryItem>() {
        return Some(item.get_temp_index());
    }
    if let Some(item) = item.as_any().downcast_ref::<TemporaryItem>() {
        return Some(item.get_temp_index());
    }
    None
}

/// Unwraps the `HasTempIndex` chain with the same temp index
/// (Java `while ((val instanceof HasTempIndex) &&
// HasTempIndex.getTempIndex() == tempIndex) val = val.value;`).
#[must_use]
pub fn unwrap_temp_chain(
    item_id: crate::graph::item_arena::ItemId,
    temp_index: i32,
) -> crate::graph::item_arena::ItemId {
    let mut current_id = item_id;
    while temp_index_of(current_id) == Some(temp_index) {
        match crate::graph::unit_arena::must_rc(current_id).base().value {
            Some(next_id) => {
                current_id = next_id;
            }
            None => break,
        }
    }
    current_id
}
