// SPDX-License-Identifier: LGPL-3.0-or-later
//! Hooks and small helpers of the `Graph` loop walk (split of
//! `Graph.java`): break-candidate/switch hooks, loop/throw
//! clearing, and parts-outside-try search.

use crate::flash::base_local_data::BaseLocalData;
use crate::graph::graph::Graph;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::loop_::LoopRef;
use crate::graph::throw_state::ThrowState;

impl Graph {
    /// Whether a part can be a break candidate (Java
    /// `canBeBreakCandidate` hook; base true).
    pub fn can_be_break_candidate(
        &self,
        _local_data: &dyn BaseLocalData,
        _part: &GraphPartRef,
        _throw_states: &[ThrowState],
    ) -> bool {
        true
    }

    /// Hook run for each walked part (Java `checkGetLoopsPart`;
    /// base no-op).
    pub fn check_get_loops_part(&self, _part: &GraphPartRef) {}

    /// Whether a part is a switch (Java `partIsSwitch` hook;
    /// base false).
    #[must_use]
    pub fn part_is_switch(&self, _part: &GraphPartRef) -> bool {
        false
    }

    pub(crate) fn clear_loops(loops: &[LoopRef]) {
        for loop_ref in loops {
            loop_ref.borrow_mut().phase = 0;
        }
    }

    pub(crate) fn clear_throw_states(throw_states: &mut [ThrowState]) {
        for ts in throw_states.iter_mut() {
            ts.state = 0;
        }
    }
}
