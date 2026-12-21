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
pub fn temp_index_of(item: &dyn GraphTargetItem) -> Option<i32> {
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
#[expect(clippy::expect_used, reason = "holder was just assigned above")]
pub fn unwrap_temp_chain(
    item: &dyn GraphTargetItem,
    temp_index: i32,
) -> crate::graph::item_arena::ItemRc {
    let mut holder: Option<crate::graph::item_arena::ItemRc> = None;
    let mut current: &dyn GraphTargetItem = item;
    while temp_index_of(current) == Some(temp_index) {
        match current
            .base()
            .value
            .and_then(crate::graph::item_arena::item_rc)
        {
            Some(rc) => {
                holder = Some(rc);
                current = &***holder.as_ref().expect("just set");
            }
            None => break,
        }
    }
    match holder.clone() {
        Some(rc) => rc,
        None => std::rc::Rc::new(current.clone_box()),
    }
}
