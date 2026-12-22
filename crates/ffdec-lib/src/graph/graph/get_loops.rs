// SPDX-License-Identifier: LGPL-3.0-or-later
//! Loop detection walk of `Graph` (split of `Graph.java`):
//! `getLoops`/`getLoopsWalk`/`findPartsOutsideTry` and the
//! break-candidate hooks.
//!
//! Java `List<Loop>`/`List<ThrowState>` mutation becomes
//! `&mut Vec<LoopRef>` / `&mut [ThrowState]`; candidate lists are
//! snapshotted and written back per phase (RefCell borrows
//! cannot be held across `leadsTo` calls, which reset loop
//! marks). Java `HashMap` iteration order over removed
//! candidates is unspecified — insertion order is used.
//! Java `==` identity checks on parts are `Rc::ptr_eq`;
//! list/set membership is `(start, end)` equality.

use std::rc::Rc;

use crate::flash::base_local_data::BaseLocalData;
use crate::graph::graph::GraphContext;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_part::contains_part;
use crate::graph::graph_part::reachability::leads_to;
use crate::graph::graph_source::GraphSource;
use crate::graph::loop_::{Loop, LoopRef};
use crate::graph::throw_state::ThrowState;

fn opt_ptr_eq(a: Option<&GraphPartRef>, b: &GraphPartRef) -> bool {
    a.is_some_and(|part| Rc::ptr_eq(part, b))
}

impl GraphContext {
    /// Walks parts detecting loops (Java `getLoopsWalk`).
    #[expect(
        clippy::too_many_arguments,
        clippy::cognitive_complexity,
        clippy::too_many_lines,
        clippy::needless_pass_by_value,
        reason = "mirrors the 9-argument Java getLoopsWalk, kept whole; stopPart list cloned per branch as in Java"
    )]
    pub(crate) fn get_loops_walk(
        &mut self,
        code: &Rc<dyn GraphSource>,
        local_data: &dyn BaseLocalData,
        part_in: GraphPartRef,
        loops: &mut Vec<LoopRef>,
        throw_states: &mut [ThrowState],
        stop_part: Option<Vec<GraphPartRef>>,
        _first: bool,
        visited: &mut Vec<GraphPartRef>,
        level: i32,
    ) {
        let mut part = part_in;
        'loopwalk: loop {
            let Some(checked) = self.check_part(local_data, None, &part) else {
                return;
            };
            part = checked;
            if !contains_part(visited, &part) {
                visited.push(part.clone());
            }
            self.check_get_loops_part(&part);

            let mut last_p1: Option<LoopRef> = None;
            for el in loops.iter() {
                let borrowed = el.borrow();
                if borrowed.phase == 1 && borrowed.loop_break.is_none() {
                    last_p1 = if opt_ptr_eq(borrowed.loop_continue.as_ref(), &part) {
                        None
                    } else {
                        Some(el.clone())
                    };
                }
            }

            let mut can_be_candidate = true;
            if let Some(last_loop) = &last_p1 {
                let last_continue = last_loop.borrow().loop_continue.clone();
                for ts in throw_states.iter() {
                    let cont_in_catch = last_continue
                        .as_ref()
                        .is_some_and(|c| contains_part(&ts.catch_parts, c));
                    if !cont_in_catch && contains_part(&ts.catch_parts, &part) {
                        can_be_candidate = false;
                        break;
                    }
                }
            }

            let mut is_loop = false;
            let mut current_loop: Option<LoopRef> = None;
            let mut early_return = false;
            {
                // Java try block (finally restores ts.state = 1).
                if let Some(last_loop) = last_p1.clone()
                    && can_be_candidate
                    && self.can_be_break_candidate(local_data, &part, throw_states)
                {
                    if contains_part(&last_loop.borrow().break_candidates, &part) {
                        let mut borrowed = last_loop.borrow_mut();
                        borrowed.break_candidates.push(part.clone());
                        borrowed.break_candidates_levels.push(level);
                        early_return = true;
                    } else {
                        let loops2: Vec<LoopRef> = loops
                            .iter()
                            .filter(|el| !Rc::ptr_eq(el, &last_loop))
                            .cloned()
                            .collect();
                        for ts in throw_states.iter_mut() {
                            if contains_part(&ts.throwing_parts, &part) {
                                ts.state *= -1;
                            }
                        }
                        let last_continue = last_loop.borrow().loop_continue.clone();
                        let leads = last_continue.as_ref().is_some_and(|target| {
                            leads_to(
                                local_data,
                                self,
                                code.as_ref(),
                                &part,
                                target,
                                &loops2,
                                &*throw_states,
                                false,
                            )
                        });
                        for ts in throw_states.iter_mut() {
                            if contains_part(&ts.throwing_parts, &part) {
                                ts.state *= -1;
                            }
                        }
                        if !leads && last_loop.borrow().break_candidates_locked == 0 {
                            let mut borrowed = last_loop.borrow_mut();
                            borrowed.break_candidates.push(part.clone());
                            borrowed.break_candidates_levels.push(level);
                            early_return = true;
                        }
                    }
                }

                if !early_return {
                    for el in loops.iter() {
                        if opt_ptr_eq(el.borrow().loop_continue.as_ref(), &part) {
                            early_return = true;
                            break;
                        }
                    }
                }
                if !early_return {
                    if stop_part
                        .as_ref()
                        .is_some_and(|sp| contains_part(sp, &part))
                    {
                        early_return = true;
                    } else {
                        part.borrow_mut().level = level;
                        is_loop = leads_to(
                            local_data,
                            self,
                            code.as_ref(),
                            &part,
                            &part.clone(),
                            loops.as_slice(),
                            &*throw_states,
                            false,
                        );
                        if is_loop {
                            let created = Loop::new(
                                i64::try_from(loops.len()).unwrap_or(i64::MAX),
                                Some(part.clone()),
                                None,
                            );
                            {
                                let mut borrowed = created.borrow_mut();
                                borrowed.stop_parts = stop_part.clone().unwrap_or_default();
                                borrowed.phase = 1;
                            }
                            loops.push(created.clone());
                            current_loop = Some(created);
                        }
                    }
                }
            }
            for ts in throw_states.iter_mut() {
                if contains_part(&ts.throwing_parts, &part) {
                    ts.state = 1;
                }
            }
            if early_return {
                return;
            }

            let throw_targets: Vec<GraphPartRef> = throw_states
                .iter()
                .filter(|ts| contains_part(&ts.throwing_parts, &part))
                .filter_map(|ts| ts.target_part.clone())
                .collect();
            for target in throw_targets {
                if !contains_part(visited, &target) {
                    self.get_loops_walk(
                        code,
                        local_data,
                        target,
                        loops,
                        throw_states,
                        stop_part.clone(),
                        false,
                        visited,
                        level,
                    );
                }
            }

            if let Some(tail) = self.walk_branches(
                code,
                local_data,
                &part,
                loops,
                throw_states,
                stop_part.clone(),
                visited,
                level,
                is_loop,
                current_loop.is_some(),
            ) {
                // Java also sets its (never-read) `first` flag.
                part = tail;
                continue 'loopwalk;
            }

            if is_loop && let Some(current) = current_loop.clone() {
                self.finalize_loop(
                    code,
                    local_data,
                    &current,
                    loops,
                    throw_states,
                    stop_part.clone(),
                    visited,
                    level,
                );
            }
            break;
        }
    }

    /// Branch recursion of the walk (Java inline phases of
    /// `getLoopsWalk`): two-way (common part), many-way/switch
    /// (most common part), and single-next handling. Returns
    /// `Some(next)` when the walk should tail-continue at that
    /// part (Java `continue loopwalk`).
    #[expect(
        clippy::too_many_arguments,
        clippy::needless_pass_by_value,
        reason = "Java getLoopsWalk branch working set, split by phase"
    )]
    #[expect(
        clippy::too_many_lines,
        reason = "three Java branch shapes kept together"
    )]
    fn walk_branches(
        &mut self,
        code: &Rc<dyn GraphSource>,
        local_data: &dyn BaseLocalData,
        part: &GraphPartRef,
        loops: &mut Vec<LoopRef>,
        throw_states: &mut [ThrowState],
        stop_part: Option<Vec<GraphPartRef>>,
        visited: &mut Vec<GraphPartRef>,
        level: i32,
        is_loop: bool,
        has_current_loop: bool,
    ) -> Option<GraphPartRef> {
        let next_parts = part.borrow().next_parts.clone();
        if next_parts.len() == 2 && !self.part_is_switch(part) {
            let next = self.get_common_part(
                local_data,
                Some(part),
                &next_parts,
                loops.as_slice(),
                &*throw_states,
            );
            let mut stop2 = stop_part.clone().unwrap_or_default();
            if let Some(n) = &next {
                stop2.push(n.clone());
            }
            if next.as_ref().is_none_or(|n| !Rc::ptr_eq(n, &next_parts[0])) {
                self.get_loops_walk(
                    code,
                    local_data,
                    next_parts[0].clone(),
                    loops,
                    throw_states,
                    Some(stop2.clone()),
                    false,
                    visited,
                    level + 1,
                );
            }
            if next.as_ref().is_none_or(|n| !Rc::ptr_eq(n, &next_parts[1])) {
                self.get_loops_walk(
                    code,
                    local_data,
                    next_parts[1].clone(),
                    loops,
                    throw_states,
                    Some(stop2),
                    false,
                    visited,
                    level + 1,
                );
            }
            if let Some(n) = next {
                self.get_loops_walk(
                    code,
                    local_data,
                    n,
                    loops,
                    throw_states,
                    stop_part.clone(),
                    false,
                    visited,
                    level,
                );
            }
        } else if next_parts.len() > 2 || self.part_is_switch(part) {
            let next = self.get_most_common_part(
                local_data,
                &next_parts,
                loops.as_slice(),
                &*throw_states,
                stop_part.as_deref().unwrap_or(&[]),
            );
            for p in &next_parts {
                let mut stop2 = stop_part.clone().unwrap_or_default();
                if let Some(n) = &next {
                    stop2.push(n.clone());
                }
                for p2 in &next_parts {
                    if !Rc::ptr_eq(p2, p) && !contains_part(&stop2, p2) {
                        stop2.push(p2.clone());
                    }
                }
                if next.as_ref().is_none_or(|n| !Rc::ptr_eq(n, p)) {
                    self.get_loops_walk(
                        code,
                        local_data,
                        p.clone(),
                        loops,
                        throw_states,
                        Some(stop2),
                        false,
                        visited,
                        level + 1,
                    );
                }
            }
            if let Some(n) = next {
                self.get_loops_walk(
                    code,
                    local_data,
                    n,
                    loops,
                    throw_states,
                    stop_part.clone(),
                    false,
                    visited,
                    level,
                );
            }
        } else if next_parts.len() == 1 {
            if !is_loop || !has_current_loop {
                // Java also sets its (never-read) `first` flag.
                return Some(next_parts[0].clone());
            }
            self.get_loops_walk(
                code,
                local_data,
                next_parts[0].clone(),
                loops,
                throw_states,
                stop_part.clone(),
                false,
                visited,
                level,
            );
        }
        None
    }
}
