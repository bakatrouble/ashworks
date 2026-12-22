// SPDX-License-Identifier: LGPL-3.0-or-later
//! Loop finalization of `Graph` (split of `Graph.java` at the
//! break-candidate finalization seam): candidate cleanup,
//! throw-state replacement, stop-part filtering, candidate
//! merging, winner selection, phase propagation, and re-walks.
//! See `get_loops.rs` for the module-level porting notes.

use std::rc::Rc;

use crate::flash::base_local_data::BaseLocalData;
use crate::graph::graph::GraphContext;
use crate::graph::graph_part::reachability::leads_to;
use crate::graph::graph_part::{GraphPartRef, contains_part};
use crate::graph::graph_source::GraphSource;
use crate::graph::loop_::LoopRef;
use crate::graph::throw_state::ThrowState;

fn removed_upsert(removed: &mut Vec<(GraphPartRef, i32)>, key: &GraphPartRef, level: i32) {
    use crate::graph::graph_part::part_eq;
    if let Some(entry) = removed.iter_mut().find(|(known, _)| part_eq(known, key)) {
        entry.1 = level;
    } else {
        removed.push((key.clone(), level));
    }
}

impl GraphContext {
    /// Loop detection entry (Java private `getLoops`): clears
    /// phases/states, walks, clears again.
    pub fn get_loops(
        &mut self,
        local_data: &dyn BaseLocalData,
        first_part: &GraphPartRef,
        loops: &mut Vec<LoopRef>,
        throw_states: &mut [ThrowState],
        stop_part: Option<&[GraphPartRef]>,
    ) {
        Self::clear_loops(loops);
        Self::clear_throw_states(throw_states);
        let Some(code) = self.code.clone() else {
            Self::clear_loops(loops);
            Self::clear_throw_states(throw_states);
            return;
        };
        self.get_loops_walk(
            &code,
            local_data,
            first_part.clone(),
            loops,
            throw_states,
            stop_part.map(<[GraphPartRef]>::to_vec),
            true,
            &mut Vec::new(),
            0,
        );
        Self::clear_loops(loops);
        Self::clear_throw_states(throw_states);
    }

    /// Parts outside a try block reachable from `part` (Java
    /// `findPartsOutsideTry`).
    pub(crate) fn find_parts_outside_try(
        ts: &ThrowState,
        part: &GraphPartRef,
        ret: &mut Vec<GraphPartRef>,
        visited: &mut Vec<GraphPartRef>,
    ) {
        if contains_part(visited, part) {
            return;
        }
        visited.push(part.clone());
        if !contains_part(&ts.throwing_parts, part) {
            ret.push(part.clone());
            return;
        }
        for next in part.borrow().next_parts.clone() {
            Self::find_parts_outside_try(ts, &next, ret, visited);
        }
    }

    /// Finalizes a detected loop (Java inline phases of
    /// `getLoopsWalk` after loop creation).
    #[expect(
        clippy::too_many_arguments,
        clippy::cognitive_complexity,
        clippy::too_many_lines,
        reason = "Java getLoopsWalk finalization phases kept sequential"
    )]
    pub(crate) fn finalize_loop(
        &mut self,
        code: &Rc<dyn GraphSource>,
        local_data: &dyn BaseLocalData,
        current_loop: &LoopRef,
        loops: &mut Vec<LoopRef>,
        throw_states: &mut [ThrowState],
        stop_part: Option<Vec<GraphPartRef>>,
        visited: &mut Vec<GraphPartRef>,
        level: i32,
    ) {
        use crate::graph::graph_part::part_eq;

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
            if self.check_part(local_data, None, &cands[i]).is_none() {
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
            for ts in throw_states.iter() {
                if contains_part(&ts.throwing_parts, &cand)
                    && ts
                        .start_part
                        .as_ref()
                        .is_none_or(|sp| !Rc::ptr_eq(sp, &cand))
                {
                    if cont_throw_states == cand_throw_states {
                        let mut outside: Vec<GraphPartRef> = Vec::new();
                        Self::find_parts_outside_try(ts, &cand, &mut outside, &mut Vec::new());
                        let local_data_ref: &dyn BaseLocalData = local_data;
                        outside.retain(|outside_part| {
                            self.can_be_break_candidate(
                                local_data_ref,
                                outside_part,
                                &*throw_states,
                            )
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

        // Candidates passing through the last stop part win.
        let mut removed_x: Vec<GraphPartRef> = Vec::new();
        let stop_parts = current_loop.borrow().stop_parts.clone();
        if let Some(sp) = stop_parts.last().cloned() {
            let mut left: Vec<usize> = Vec::new();
            for (idx, cand) in cands.iter().enumerate() {
                if Rc::ptr_eq(cand, &sp)
                    || leads_to(
                        local_data,
                        self,
                        code.as_ref(),
                        cand,
                        &sp,
                        &[],
                        &*throw_states,
                        false,
                    )
                {
                    left.push(idx);
                }
            }
            if !left.is_empty() {
                for idx in (0..cands.len()).rev() {
                    if !left.contains(&idx) {
                        removed_x.push(cands[idx].clone());
                    }
                }
            }
        }

        // Merge candidates leading to each other.
        loop {
            let mut found: Option<GraphPartRef> = None;
            'pair: for c1 in 0..cands.len() {
                let cur_lev = levels.get(c1).copied().unwrap_or(0);
                for c2 in 0..cands.len() {
                    let left_cand = cands[c1].clone();
                    let right_cand = cands[c2].clone();
                    if Rc::ptr_eq(&left_cand, &right_cand) {
                        continue;
                    }
                    if leads_to(
                        local_data,
                        self,
                        code.as_ref(),
                        &left_cand,
                        &right_cand,
                        loops.as_slice(),
                        &*throw_states,
                        false,
                    ) {
                        let cur_lev2 = levels.get(c2).copied().unwrap_or(0);
                        let (mut lev1, mut lev2) = (i32::MAX, i32::MAX);
                        for (idx, candidate) in cands.iter().enumerate() {
                            let lev = levels.get(idx).copied().unwrap_or(i32::MAX);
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
                        cands.push(other);
                        levels.push(lev);
                        found = Some(found_part);
                        break 'pair;
                    }
                }
            }
            let Some(found_part) = found else { break };
            let mut maxlevel = 0;
            while contains_part(&cands, &found_part) {
                let Some(ind) = cands.iter().position(|cand| part_eq(cand, &found_part)) else {
                    break;
                };
                cands.remove(ind);
                let lev = if ind < levels.len() {
                    levels.remove(ind)
                } else {
                    0
                };
                maxlevel = maxlevel.max(lev);
            }
            if let Some((_, lvl)) = removed.iter().find(|(k, _)| part_eq(k, &found_part)) {
                maxlevel = maxlevel.max(*lvl);
            }
            removed_upsert(&mut removed, &found_part, maxlevel);
            if cands.len() <= 1 {
                break;
            }
        }

        // Winner by occurrence count (ties: shorter path).
        let mut counts: Vec<(GraphPartRef, i32)> = Vec::new();
        let mut winner: Option<GraphPartRef> = None;
        let mut winner_count = 0;
        for cand in &cands {
            if contains_part(&removed_x, cand) {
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
        for (idx, cand) in cands.iter().enumerate() {
            let is_winner = winner
                .as_ref()
                .is_some_and(|winner_part| Rc::ptr_eq(cand, winner_part));
            if !is_winner {
                let mut lev = levels.get(idx).copied().unwrap_or(0);
                if let Some((_, removed_lev)) =
                    removed.iter().find(|(known, _)| part_eq(known, cand))
                {
                    lev = lev.max(*removed_lev);
                }
                removed_upsert(&mut removed, cand, lev);
            }
        }

        {
            let mut borrowed = current_loop.borrow_mut();
            borrowed.loop_break = winner;
            borrowed.break_candidates.clear();
            // Java does not clear breakCandidatesLevels here
            // (orphaned levels) — replicated faithfully.
            borrowed.phase = 2;
        }

        let loops_snapshot = loops.clone();
        let mut start = false;
        for el in &loops_snapshot {
            if start {
                el.borrow_mut().phase = 1;
            }
            if Rc::ptr_eq(el, current_loop) {
                start = true;
            }
        }

        let mut removed_visited: Vec<GraphPartRef> = Vec::new();
        for (removed_part, removed_level) in removed.clone() {
            if contains_part(&removed_visited, &removed_part) {
                continue;
            }
            self.get_loops_walk(
                code,
                local_data,
                removed_part.clone(),
                loops,
                throw_states,
                stop_part.clone(),
                false,
                visited,
                removed_level,
            );
            removed_visited.push(removed_part);
        }

        let mut start = false;
        for el in &loops_snapshot {
            if Rc::ptr_eq(el, current_loop) {
                start = true;
            }
            if start {
                el.borrow_mut().phase = 2;
            }
        }

        // Bound in a statement first: an `if let` scrutinee
        // temporary would keep the loop RefCell borrowed through
        // the re-walk below, breaking its `leadsTo` mark reset.
        let loop_break = current_loop.borrow().loop_break.clone();
        if let Some(loop_break) = loop_break {
            self.get_loops_walk(
                code,
                local_data,
                loop_break,
                loops,
                throw_states,
                stop_part,
                false,
                visited,
                level,
            );
        }
    }
}
