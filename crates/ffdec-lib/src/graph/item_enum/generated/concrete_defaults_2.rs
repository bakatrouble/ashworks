// SPDX-License-Identifier: LGPL-3.0-or-later
//! Inherent default-method shims for concrete item types
//! that relied on the former `GraphTargetItem` trait
//! defaults when called on the concrete type (Java
//! `GraphTargetItem` default bodies).

use crate::graph::graph_part::GraphPartRef;
use crate::graph::unit_arena::must_source_rc;

use crate::graph::model::unary_op_item::UnaryOpItemBase;
use crate::graph::model::while_item::WhileItem;

impl UnaryOpItemBase {
    /// Java default `get_first_part`.
    pub(crate) fn get_first_part(&self) -> Option<GraphPartRef> {
        super::super::super::graph_target_item::defaults::first_part(self.base())
    }
}

impl WhileItem {
    /// Java default `get_first_part`.
    pub(crate) fn get_first_part(&self) -> Option<GraphPartRef> {
        super::super::super::graph_target_item::defaults::first_part(self.base())
    }
    /// Java default `get_line`.
    pub(crate) fn get_line(&self) -> i32 {
        self.base()
            .src
            .as_ref()
            .map_or(0, |src| must_source_rc(*src).get_line())
    }
}
