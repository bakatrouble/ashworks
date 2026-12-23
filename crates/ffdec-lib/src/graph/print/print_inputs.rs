// SPDX-License-Identifier: LGPL-3.0-or-later
//! Argument bundle for `print_graph::print_graph_inner`
//! (split out for the 400-line layout limit).

use crate::graph::graph_part::GraphPartRef;
use crate::graph::ir::print_arena::StmtList;
use crate::graph::stop_part_kind::StopPartKind;

/// Arguments for [`super::print_graph::print_graph_inner`].
/// Read-only inputs of [`print_session_setup`].
pub(crate) struct PrintGraphInnerInputs {
    pub parent_in: Option<GraphPartRef>,
    pub part_in: Option<GraphPartRef>,
    pub stop_part_in: Option<Vec<GraphPartRef>>,
    pub stop_part_kind_in: Option<Vec<StopPartKind>>,
    pub ret_in: Option<StmtList>,
    pub recursion_level: i32,
}
