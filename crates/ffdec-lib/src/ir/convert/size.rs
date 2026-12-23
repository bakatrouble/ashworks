// SPDX-License-Identifier: LGPL-3.0-or-later
//! Unfolded-size counting for the production
//! computed-value guard. Old item trees
//! are `Box` trees except `LocalRegAvm2Item`'s
//! `computed_value`, an `Rc` shared DAG: converting a
//! computed value unfolds that DAG per reference
//! (tree size can be exponential in the DAG size on
//! pathological corpus bodies — idx372/idx17866
//! measured unbounded RSS/time on a loaded host flag-on).
//! The counter therefore memoizes subtree sizes by
//! node identity and saturates above the cap: its own
//! cost is linear in distinct nodes plus edges, never
//! in the unfolded size.

use std::collections::HashMap;

use crate::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::with_item;
use crate::numconv::wrap_usize_u32;

/// Production cap (unfolded nodes) for converted
/// `computed_value` trees; larger computed values
/// convert as `Local { computed: None }` (register
/// identity only — eval/simplify treat the local as
/// unknown, the eventual SetLocal-recorded IR is the
/// authoritative source once the output flip lands).
/// Dual tests leave the limit unset (unlimited).
pub const COMPUTED_LIMIT: usize = 1024;

/// Unfolded size of `root`, saturating: returns a
/// value `> cap` as soon as the unfolded count
/// exceeds it (exact count at or below the cap).
#[must_use]
pub fn unfolded_size_capped(root: ItemId, cap: usize) -> usize {
    let mut counter = Counter {
        cap,
        count: 0,
        memo: HashMap::new(),
    };
    counter.add(root);
    counter.count
}

struct Counter {
    cap: usize,
    count: usize,
    memo: HashMap<usize, usize>,
}

impl Counter {
    fn add(&mut self, item_id: ItemId) {
        if self.count > self.cap {
            return;
        }
        let key = wrap_usize_u32(item_id.0);
        if let Some(size) = self.memo.get(&key) {
            self.count = self.count.saturating_add(*size);
            return;
        }
        let start = self.count;
        self.count = self.count.saturating_add(1);
        let computed = with_item(item_id, |item| {
            item.visit_children(self);
            item.as_any()
                .downcast_ref::<LocalRegAvm2Item>()
                .and_then(|reg| reg.computed_value)
        })
        .unwrap_or_default();
        if let Some(computed) = computed {
            self.add(computed);
        }
        if self.count <= self.cap {
            self.memo.insert(key, self.count - start);
        }
    }
}

impl GraphTargetVisitorInterface for Counter {
    fn visit(&mut self, item: ItemId) -> bool {
        self.add(item);
        self.count <= self.cap
    }
}
