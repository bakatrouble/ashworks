// SPDX-License-Identifier: LGPL-3.0-or-later
//! Argument bundles for the loop-detection walk in
//! `get_loops` (split out for the 400-line layout
//! limit).

use std::rc::Rc;

use crate::base_local_data::BaseLocalData;
use crate::graph_part::GraphPartRef;
use crate::graph_source::GraphSource;
use crate::loop_::LoopRef;
use crate::throw_state::ThrowState;

/// Arguments for [`super::get_loops::get_loops_walk`].
/// Read-only inputs of [`get_loops_walk`].
pub struct GetLoopsWalkInputs<'a> {
    pub code: &'a Rc<dyn GraphSource>,
    pub local_data: &'a dyn BaseLocalData,
    pub part_in: &'a GraphPartRef,
    pub stop_part: Option<&'a [GraphPartRef]>,
    pub level: i32,
}

/// Mutable outputs of [`get_loops_walk`].
pub struct GetLoopsWalkOutputs<'a> {
    pub loops: &'a mut Vec<LoopRef>,
    pub throw_states: &'a mut [ThrowState],
    pub visited: &'a mut Vec<GraphPartRef>,
}

/// Read-only inputs of [`walk_branches`].
pub struct WalkBranchesInputs<'a> {
    pub code: &'a Rc<dyn GraphSource>,
    pub local_data: &'a dyn BaseLocalData,
    pub part: &'a GraphPartRef,
    pub stop_part: Option<&'a [GraphPartRef]>,
    pub level: i32,
    pub is_loop: bool,
    pub has_current_loop: bool,
}

/// Mutable outputs of [`walk_branches`].
pub struct WalkBranchesOutputs<'a> {
    pub loops: &'a mut Vec<LoopRef>,
    pub throw_states: &'a mut [ThrowState],
    pub visited: &'a mut Vec<GraphPartRef>,
}
