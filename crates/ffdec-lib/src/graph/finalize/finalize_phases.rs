// SPDX-License-Identifier: LGPL-3.0-or-later
//! Phase helpers of `finalize_loop` (split of
//! `finalize.rs` for the layout limit): candidate
//! collection, stop-part filtering, merging, and
//! winner selection over shared `CandidateState`.

use crate::graph::graph_part::reachability::LeadsToInputs;
use std::rc::Rc;

use crate::graph::GraphContext;
use crate::graph::base_local_data::BaseLocalData;
use crate::graph::graph_part::reachability::leads_to;
use crate::graph::graph_part::{GraphPartRef, contains_part};
use crate::graph::graph_source::GraphSource;
use crate::graph::hooks::hooks_dispatch::check_part;
use crate::graph::hooks::loop_hooks::can_be_break_candidate;
use crate::graph::loop_::LoopRef;
use crate::graph::throw_state::ThrowState;

use super::loop_finalize::{find_parts_outside_try, removed_upsert};

/// Candidate vectors threaded through the finalization
/// phases of `finalize_loop`.
pub(super) struct CandidateState {
    pub(super) cands: Vec<GraphPartRef>,
    pub(super) levels: Vec<i32>,
    pub(super) removed: Vec<(GraphPartRef, i32)>,
    pub(super) removed_x: Vec<GraphPartRef>,
}

pub(super) fn phase_collect_candidates(
    graph: &mut GraphContext,
    local_data: &dyn BaseLocalData,
    current_loop: &LoopRef,
    throw_states: &[ThrowState],
) -> CandidateState {
    let (mut cands, mut levels) = {
        let borrowed = current_loop.borrow();
        (
            borrowed.break_candidates.clone(),
            borrowed.break_candidates_levels.clone(),
        )
    };
    // Drop candidates checkPart rejects (Java null check).
    let mut i = 0;
    while i < cands.len() {
        if check_part(graph, local_data, None, &cands[i]).is_none() {
            cands.remove(i);
            if i < levels.len() {
                levels.remove(i);
            }
        } else {
            i += 1;
        }
    }
    let cont_throw_states: Vec<i32> = {
        let cont = current_loop.borrow().loop_continue.clone();
        throw_states
            .iter()
            .filter(|ts| {
                cont.as_ref()
                    .is_some_and(|c| contains_part(&ts.throwing_parts, c))
            })
            .map(|ts| ts.exception_id)
            .collect()
    };
    let mut removed: Vec<(GraphPartRef, i32)> = Vec::new();
    let mut c = 0;
    while c < cands.len() {
        let cand = cands[c].clone();
        let mut cand_throw_states: Vec<i32> = Vec::new();
        let mut replaced = false;
        for ts in throw_states {
            if contains_part(&ts.throwing_parts, &cand)
                && ts
                    .start_part
                    .as_ref()
                    .is_none_or(|sp| !Rc::ptr_eq(sp, &cand))
            {
                if cont_throw_states == cand_throw_states {
                    let mut outside: Vec<GraphPartRef> = Vec::new();
                    find_parts_outside_try(ts, &cand, &mut outside, &mut Vec::new());
                    let local_data_ref: &dyn BaseLocalData = local_data;
                    outside.retain(|outside_part| {
                        can_be_break_candidate(graph, local_data_ref, outside_part, throw_states)
                    });
                    let bc_level = levels.get(c).copied().unwrap_or(0);
                    removed_upsert(&mut removed, &cand, bc_level);
                    cands.remove(c);
                    if c < levels.len() {
                        levels.remove(c);
                    }
                    for outside_part in &outside {
                        cands.insert(c, outside_part.clone());
                        levels.insert(c, bc_level);
                    }
                    replaced = true;
                    break;
                }
                cand_throw_states.push(ts.exception_id);
            }
        }
        if replaced {
            continue;
        }
        c += 1;
    }
    CandidateState {
        cands,
        levels,
        removed,
        removed_x: Vec::new(),
    }
}

pub(super) fn phase_stop_winners(
    graph: &mut GraphContext,
    code: &Rc<dyn GraphSource>,
    local_data: &dyn BaseLocalData,
    throw_states: &[ThrowState],
    current_loop: &LoopRef,
    st: &mut CandidateState,
) {
    // Candidates passing through the last stop part win.
    let stop_parts = current_loop.borrow().stop_parts.clone();
    if let Some(sp) = stop_parts.last().cloned() {
        let mut left: Vec<usize> = Vec::new();
        for (idx, cand) in st.cands.iter().enumerate() {
            if Rc::ptr_eq(cand, &sp)
                || leads_to(LeadsToInputs {
                    local_data,
                    gr: graph,
                    code: code.as_ref(),
                    from: cand,
                    part: &sp,
                    loops: &[],
                    throw_states,
                    first_can_be_loop_continue: false,
                })
            {
                left.push(idx);
            }
        }
        if !left.is_empty() {
            for idx in (0..st.cands.len()).rev() {
                if !left.contains(&idx) {
                    st.removed_x.push(st.cands[idx].clone());
                }
            }
        }
    }
}

pub(super) fn phase_merge_candidates(
    graph: &mut GraphContext,
    code: &Rc<dyn GraphSource>,
    local_data: &dyn BaseLocalData,
    throw_states: &[ThrowState],
    loops: &[LoopRef],
    st: &mut CandidateState,
) {
    use crate::graph::graph_part::part_eq;

    // Merge candidates leading to each other.
    loop {
        let mut found: Option<GraphPartRef> = None;
        'pair: for c1 in 0..st.cands.len() {
            let cur_lev = st.levels.get(c1).copied().unwrap_or(0);
            for c2 in 0..st.cands.len() {
                let left_cand = st.cands[c1].clone();
                let right_cand = st.cands[c2].clone();
                if Rc::ptr_eq(&left_cand, &right_cand) {
                    continue;
                }
                if leads_to(LeadsToInputs {
                    local_data,
                    gr: graph,
                    code: code.as_ref(),
                    from: &left_cand,
                    part: &right_cand,
                    loops,
                    throw_states,
                    first_can_be_loop_continue: false,
                }) {
                    let cur_lev2 = st.levels.get(c2).copied().unwrap_or(0);
                    let (mut lev1, mut lev2) = (i32::MAX, i32::MAX);
                    for (idx, candidate) in st.cands.iter().enumerate() {
                        let lev = st.levels.get(idx).copied().unwrap_or(i32::MAX);
                        if Rc::ptr_eq(candidate, &left_cand) {
                            lev1 = lev1.min(lev);
                        }
                        if Rc::ptr_eq(candidate, &right_cand) {
                            lev2 = lev2.min(lev);
                        }
                    }
                    let (found_part, other, lev) = if lev1 <= lev2 {
                        (right_cand.clone(), left_cand.clone(), cur_lev)
                    } else {
                        (left_cand.clone(), right_cand.clone(), cur_lev2)
                    };
                    st.cands.push(other);
                    st.levels.push(lev);
                    found = Some(found_part);
                    break 'pair;
                }
            }
        }
        let Some(found_part) = found else { break };
        let mut maxlevel = 0;
        while contains_part(&st.cands, &found_part) {
            let Some(ind) = st.cands.iter().position(|cand| part_eq(cand, &found_part)) else {
                break;
            };
            st.cands.remove(ind);
            let lev = if ind < st.levels.len() {
                st.levels.remove(ind)
            } else {
                0
            };
            maxlevel = maxlevel.max(lev);
        }
        if let Some((_, lvl)) = st.removed.iter().find(|(k, _)| part_eq(k, &found_part)) {
            maxlevel = maxlevel.max(*lvl);
        }
        removed_upsert(&mut st.removed, &found_part, maxlevel);
        if st.cands.len() <= 1 {
            break;
        }
    }
}

pub(super) fn phase_pick_winner(
    current_loop: &LoopRef,
    loops: &[LoopRef],
    st: &mut CandidateState,
) {
    use crate::graph::graph_part::part_eq;
    // Winner by occurrence count (ties: shorter path).
    let mut counts: Vec<(GraphPartRef, i32)> = Vec::new();
    let mut winner: Option<GraphPartRef> = None;
    let mut winner_count = 0;
    for cand in &st.cands {
        if contains_part(&st.removed_x, cand) {
            continue;
        }
        // Java: ensure 0, then increment (first sight = 1).
        if let Some(entry) = counts.iter_mut().find(|(known, _)| part_eq(known, cand)) {
            entry.1 += 1;
        } else {
            counts.push((cand.clone(), 1));
        }
        let count = counts
            .iter()
            .find(|(known, _)| part_eq(known, cand))
            .map_or(0, |(_, n)| *n);
        let other_break_candidate = loops.iter().any(|el| {
            !Rc::ptr_eq(el, current_loop) && contains_part(&el.borrow().break_candidates, cand)
        });
        if other_break_candidate {
            continue;
        }
        if count > winner_count {
            winner_count = count;
            winner = Some(cand.clone());
        } else if count == winner_count
            && let Some(current_winner) = &winner.clone()
            && cand.borrow().path.len() < current_winner.borrow().path.len()
        {
            winner = Some(cand.clone());
        }
    }
    for (idx, cand) in st.cands.iter().enumerate() {
        let is_winner = winner
            .as_ref()
            .is_some_and(|winner_part| Rc::ptr_eq(cand, winner_part));
        if !is_winner {
            let mut lev = st.levels.get(idx).copied().unwrap_or(0);
            if let Some((_, removed_lev)) =
                st.removed.iter().find(|(known, _)| part_eq(known, cand))
            {
                lev = lev.max(*removed_lev);
            }
            removed_upsert(&mut st.removed, cand, lev);
        }
    }
    {
        let mut borrowed = current_loop.borrow_mut();
        borrowed.loop_break = winner;
        borrowed.break_candidates.clear();
        // Java does not clear breakCandidatesLevels here
        // (orphaned st.levels) — replicated faithfully.
        borrowed.phase = 2;
    }
}
