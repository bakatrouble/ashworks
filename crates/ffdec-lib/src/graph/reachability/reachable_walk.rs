// SPDX-License-Identifier: LGPL-3.0-or-later
//! Reachable-parts walk of `Graph` (split of
//! `Graph.java`): `getReachableParts` with stop parts,
//! loop-snapshot scans included.

use crate::flash::base_local_data::BaseLocalData;
use crate::graph::GraphContext;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::loop_::LoopRef;
use crate::graph::reachability::graphreach_memo::graphreach_memo_get;
use crate::graph::reachability::graphreach_memo::graphreach_memo_insert;
use crate::graph::throw_state::ThrowState;

pub fn get_reachable_parts_stop(
    graph: &mut GraphContext,
    local_data: &dyn BaseLocalData,
    part: &GraphPartRef,
    ret: &mut Vec<GraphPartRef>,
    loops: &[LoopRef],
    throw_states: &[ThrowState],
    stop_parts: &[GraphPartRef],
) {
    // Memoized repeat calls: only for the
    // empty-`ret` caller shape, where the stored
    // result is the whole append delta in visit order.
    let memoize = ret.is_empty();
    if memoize
        && let Some(cached) =
            graphreach_memo_get(graph, local_data, part, loops, throw_states, stop_parts)
    {
        ret.extend(cached);
        return;
    }
    let mut st = crate::graph::reachability::reachable_walk_phases::phase_build_reach_setup(
        graph,
        part,
        ret,
        loops,
        throw_states,
        stop_parts,
    );
    crate::graph::reachability::reachable_walk_phases::phase_reach_walk(
        graph, local_data, part, ret, &mut st,
    );
    // Write snapshot marks back (legacy scans mutate
    // the shared Loop objects; later walks observe
    // the final marks).
    for snap in &st.loop_snaps {
        if let Ok(mut borrowed) = snap.loop_ref.try_borrow_mut() {
            borrowed.reachable_mark = snap.mark;
        }
    }
    if memoize {
        graphreach_memo_insert(
            graph,
            local_data,
            part,
            loops,
            throw_states,
            stop_parts,
            ret,
        );
    }
}
