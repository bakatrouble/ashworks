// SPDX-License-Identifier: LGPL-3.0-or-later
//! Argument bundle for `print_graph::print_graph_inner`
//! (split out for the 400-line layout limit).

use crate::graph::graph::GraphContext;
use crate::graph::graph::print_state::PrintCx;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::stop_part_kind::StopPartKind;
use crate::graph::translate_stack::TranslateStack;
use crate::ir::print_arena::StmtList;

/// Arguments for [`super::print_graph::print_graph_inner`].
pub(crate) struct PrintGraphInnerArgs<'a, 'b> {
    pub graph: &'a mut GraphContext,
    pub cx: &'a mut PrintCx<'b>,
    pub stack_in: &'a mut TranslateStack,
    pub parent_in: Option<GraphPartRef>,
    pub part_in: Option<GraphPartRef>,
    pub stop_part_in: Option<Vec<GraphPartRef>>,
    pub stop_part_kind_in: Option<Vec<StopPartKind>>,
    pub ret_in: Option<StmtList>,
    pub recursion_level: i32,
}
