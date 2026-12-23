// SPDX-License-Identifier: LGPL-3.0-or-later
//! `GraphItem` dispatch (generated arms; see `mod.rs`).

use crate::graph::item_arena::ItemId;

use super::GraphItem;

impl GraphItem {
    /// Java `get_through_not_compilable` dispatch.
    #[must_use]
    pub fn get_through_not_compilable(&self, self_id: ItemId) -> Option<ItemId> {
        match self {
            Self::NotCompileTimeItem(b) => b.get_through_not_compilable(self_id),
            Self::SharedItem(b) => b.get_through_not_compilable(self_id),
            _ => Some(self_id),
        }
    }
}
