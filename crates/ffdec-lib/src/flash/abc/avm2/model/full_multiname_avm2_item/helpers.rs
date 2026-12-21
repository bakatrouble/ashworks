// SPDX-License-Identifier: LGPL-3.0-or-later
//! FullMultiname helpers/trait impls split from
//! `mod` for the layout limit.

use crate::graph::graph_target_item::objects_value_equals;
use crate::graph::simple_value::SimpleValue;

use crate::flash::abc::avm2::model::avm2_item::identity::{Unwrapped, same_item_object};
use crate::flash::abc::avm2::model::avm2_item::{Avm2Item, Avm2ItemBase};

use super::FullMultinameAvm2Item;

/// Whether two optional item references are the same
/// object (Java `==` on unwrapped items; both absent
/// counts as same here, mirroring Java null == null).
pub(super) fn same_item_ref(a: Option<Unwrapped<'_>>, b: Option<Unwrapped<'_>>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a_item), Some(b_item)) => same_item_object(a_item.as_dyn(), b_item.as_dyn()),
        _ => false,
    }
}

pub(super) fn objects_value_equals_opt(
    a: Option<crate::graph::item_arena::ItemId>,
    b: Option<crate::graph::item_arena::ItemId>,
) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a_item), Some(b_item)) => objects_value_equals(a_item, b_item),
        _ => false,
    }
}

impl Avm2Item for FullMultinameAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for FullMultinameAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}
