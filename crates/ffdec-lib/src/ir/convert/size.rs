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
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;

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
pub fn unfolded_size_capped(root: &dyn GraphTargetItem, cap: usize) -> usize {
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
    fn add(&mut self, item: &dyn GraphTargetItem) {
        if self.count > self.cap {
            return;
        }
        let key = std::ptr::from_ref(item).cast::<()>() as usize;
        if let Some(size) = self.memo.get(&key) {
            self.count = self.count.saturating_add(*size);
            return;
        }
        let start = self.count;
        self.count = self.count.saturating_add(1);
        item.visit_children(self);
        if let Some(reg) = item.as_any().downcast_ref::<LocalRegAvm2Item>()
            && let Some(computed) = &reg.computed_value
        {
            self.add(&**crate::graph::unit_arena::must_rc(*computed));
        }
        if self.count <= self.cap {
            self.memo.insert(key, self.count - start);
        }
    }
}

impl GraphTargetVisitorInterface for Counter {
    fn visit(&mut self, item: crate::graph::item_arena::ItemId) -> bool {
        let item_rc = crate::graph::unit_arena::must_rc(item);
        self.add(&**item_rc);
        self.count <= self.cap
    }
}
