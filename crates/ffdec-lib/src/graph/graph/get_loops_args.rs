// SPDX-License-Identifier: LGPL-3.0-or-later
//! Argument bundles for the loop-detection walk in
//! `get_loops` (split out for the 400-line layout
//! limit).

use std::rc::Rc;

use crate::flash::base_local_data::BaseLocalData;
use crate::graph::graph::GraphContext;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_source::GraphSource;
use crate::graph::loop_::LoopRef;
use crate::graph::throw_state::ThrowState;

/// Arguments for [`super::get_loops::get_loops_walk`].
pub(crate) struct GetLoopsWalkArgs<'a> {
    pub graph: &'a mut GraphContext,
    pub code: &'a Rc<dyn GraphSource>,
    pub local_data: &'a dyn BaseLocalData,
    pub part_in: &'a GraphPartRef,
    pub loops: &'a mut Vec<LoopRef>,
    pub throw_states: &'a mut [ThrowState],
    pub stop_part: Option<&'a [GraphPartRef]>,
    pub first: bool,
    pub visited: &'a mut Vec<GraphPartRef>,
    pub level: i32,
}

/// Arguments for [`super::get_loops::walk_branches`].
pub(crate) struct WalkBranchesArgs<'a> {
    pub graph: &'a mut GraphContext,
    pub code: &'a Rc<dyn GraphSource>,
    pub local_data: &'a dyn BaseLocalData,
    pub part: &'a GraphPartRef,
    pub loops: &'a mut Vec<LoopRef>,
    pub throw_states: &'a mut [ThrowState],
    pub stop_part: Option<&'a [GraphPartRef]>,
    pub visited: &'a mut Vec<GraphPartRef>,
    pub level: i32,
    pub is_loop: bool,
    pub has_current_loop: bool,
}
