// SPDX-License-Identifier: LGPL-3.0-or-later
//! Default `getNeededSources` body (Java
//! `GraphTargetItem.getNeededSources`): `(src, pos)`,
//! then `moreSrc`, then the wrapped value's. Shared
//! by the trait default and the `BinaryOpItem`
//! override (Java `super.getNeededSources()`).

use crate::graph::graph_source_item_pos::GraphSourceItemPos;
use crate::graph::graph_target_item::GraphTargetItem;

/// See module doc.
#[must_use]
pub fn default_needed_sources<T: GraphTargetItem + ?Sized>(item: &T) -> Vec<GraphSourceItemPos> {
    let mut ret: Vec<GraphSourceItemPos> = Vec::new();
    if let Some(src) = &item.base().src {
        ret.push(GraphSourceItemPos::new(src.clone(), item.get_pos()));
    }
    ret.extend(
        item.base()
            .more_src
            .iter()
            .map(|pos| GraphSourceItemPos::new(pos.item.clone(), pos.pos)),
    );
    if let Some(value_id) = item.base().value
        && let Some(rc) = crate::graph::item_arena::item_rc(value_id)
    {
        ret.extend(rc.get_needed_sources());
    }
    ret
}
