// SPDX-License-Identifier: LGPL-3.0-or-later
//! Reachable-parts walk of `Graph` (split of
//! `Graph.java`): `getReachableParts` with stop parts,
//! loop-snapshot scans included.

use std::rc::Rc;

use crate::flash::base_local_data::BaseLocalData;
use crate::graph::graph::GraphContext;
use crate::graph::graph_part::{GraphPartRef, part_key};
use crate::graph::graph_part_queue::GraphPartQueue;
use crate::graph::graph_target_item::target_base::add_path_steps;
use crate::graph::graph_target_item::target_base::check_print_budget;
use crate::graph::loop_::LoopRef;
use crate::graph::throw_state::ThrowState;

struct LoopSnap {
    loop_ref: LoopRef,
    phase1: bool,
    mark: i32,
    cont_ptr: usize,
    break_ptr: usize,
    pre_ptr: usize,
    has_break: bool,
}

impl GraphContext {
    /// Reachable parts, not traversing successors of `stop_parts`
    /// (Java private `getReachableParts` with `stopParts`).
    #[expect(
        clippy::cognitive_complexity,
        clippy::too_many_lines,
        reason = "Java getReachableParts stack algorithm kept whole"
    )]
    pub fn get_reachable_parts_stop(
        &mut self,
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
                self.graphreach_memo_get(local_data, part, loops, throw_states, stop_parts)
        {
            ret.extend(cached);
            return;
        }
        let code_size = self.code.as_ref().map_or(0, |code| code.size());
        let start_part = part.clone();
        // Java `ret`/`stopParts`/`throwingParts` are hash
        // sets; key mirrors keep membership O(1) instead of
        // linear scans per node/edge. `ret` keeps
        // its visit order; mirrors preserve it exactly.
        let mut ret_keys: std::collections::HashSet<(i32, i32)> =
            ret.iter().map(part_key).collect();
        let stop_keys: std::collections::HashSet<(i32, i32)> =
            stop_parts.iter().map(part_key).collect();
        let mut throw_targets: std::collections::HashMap<(i32, i32), Vec<GraphPartRef>> =
            std::collections::HashMap::new();
        for ts in throw_states {
            if ts.state == 1 {
                continue;
            }
            let Some(target) = &ts.target_part else {
                continue;
            };
            for throwing in &ts.throwing_parts {
                throw_targets
                    .entry(part_key(throwing))
                    .or_default()
                    .push(target.clone());
            }
        }
        // Per-walk loop snapshot: phase/continue/break
        // identities and marks are read once (the walk
        // itself only mutates marks), instead of
        // re-borrowing every loop per node and successor.
        // Loops borrowed by enclosing frames at entry are
        // inert in the legacy scan (failed borrows read
        // as empty), so they are excluded; marks are
        // written back at walk end.
        let mut loop_snaps: Vec<LoopSnap> = Vec::with_capacity(loops.len());
        for loop_ref in loops {
            let Ok(borrowed) = loop_ref.try_borrow() else {
                continue;
            };
            let ptr_of = |slot: &Option<GraphPartRef>| {
                slot.as_ref()
                    .map_or(0, |part| Rc::as_ptr(part).cast::<u8>() as usize)
            };
            loop_snaps.push(LoopSnap {
                loop_ref: loop_ref.clone(),
                phase1: borrowed.phase == 1,
                mark: borrowed.reachable_mark,
                cont_ptr: ptr_of(&borrowed.loop_continue),
                break_ptr: ptr_of(&borrowed.loop_break),
                pre_ptr: ptr_of(&borrowed.loop_pre_continue),
                has_break: borrowed.loop_break.is_some(),
            });
        }
        // Snapshot indices by continue/break/pre-continue
        // part identity: per-node scans over all loops
        // are quadratic on loop-heavy graphs. Candidate
        // order (snapshot order) is preserved below.
        let mut cont_map: std::collections::HashMap<usize, Vec<usize>> =
            std::collections::HashMap::new();
        let mut break_map: std::collections::HashMap<usize, Vec<usize>> =
            std::collections::HashMap::new();
        let mut pre_map: std::collections::HashMap<usize, Vec<usize>> =
            std::collections::HashMap::new();
        for (idx, snap) in loop_snaps.iter().enumerate() {
            if snap.cont_ptr != 0 {
                cont_map.entry(snap.cont_ptr).or_default().push(idx);
            }
            if snap.break_ptr != 0 {
                break_map.entry(snap.break_ptr).or_default().push(idx);
            }
            if snap.pre_ptr != 0 {
                pre_map.entry(snap.pre_ptr).or_default().push(idx);
            }
        }
        // Snapshots whose mark must clear at the next
        // part pop (previous pop's marks + initial marks
        // + break marks set between pops), replacing the
        // per-pop full reset scan.
        let mut prev_marked: Vec<usize> = loop_snaps
            .iter()
            .enumerate()
            .filter(|(_, snap)| snap.mark != 0)
            .map(|(idx, _)| idx)
            .collect();
        let mut stack: Vec<GraphPartQueue> = Vec::new();
        let mut queue = GraphPartQueue::new();
        queue.push_back(part.clone());
        stack.push(queue);

        'stacknext: while !stack.is_empty() {
            // Peek the top queue (Java `stack.peek_rc()`), deciding
            // without holding a borrow across `stack.pop()`.
            enum Head {
                Part(GraphPartRef),
                Pop,
                Empty,
            }
            let head = {
                let Some(queue) = stack.last_mut() else {
                    break 'stacknext;
                };
                if !queue.is_empty() {
                    queue.pop_front().map_or(Head::Empty, Head::Part)
                } else if let Some(c_loop) = queue.current_loop.clone() {
                    let break_part = c_loop.borrow().loop_break.clone();
                    queue.current_loop = None;
                    match break_part {
                        Some(break_part) => {
                            if ret_keys.contains(&part_key(&break_part)) {
                                Head::Empty
                            } else {
                                ret_keys.insert(part_key(&break_part));
                                ret.push(break_part.clone());
                                if let Some(pos) = loop_snaps
                                    .iter()
                                    .position(|snap| Rc::ptr_eq(&snap.loop_ref, &c_loop))
                                {
                                    loop_snaps[pos].mark = 2;
                                    prev_marked.push(pos);
                                }
                                Head::Part(break_part)
                            }
                        }
                        None => Head::Empty,
                    }
                } else {
                    Head::Pop
                }
            };
            add_path_steps(1);
            // Abort mid-walk once the print budget is spent
            //: one call can otherwise burn far past
            // the budget between `printGraph` loop-top checks.
            check_print_budget();
            let current = match head {
                Head::Part(part) => part,
                Head::Pop => {
                    stack.pop();
                    continue 'stacknext;
                }
                Head::Empty => continue 'stacknext,
            };

            if !Rc::ptr_eq(&current, &start_part) && stop_keys.contains(&part_key(&current)) {
                continue 'stacknext;
            }
            // Marks reset per node (on the snapshot;
            // frozen loops excluded at entry — see the
            // snapshot note above): only the previous
            // pop's marked snapshots need clearing.
            for &idx in &prev_marked {
                loop_snaps[idx].mark = 0;
            }
            prev_marked.clear();
            let current_ptr = Rc::as_ptr(&current).cast::<u8>() as usize;
            let mut current_loop: Option<usize> = None;
            // Snapshots matching this part in any role,
            // in snapshot order (the legacy scan order).
            let mut candidates: Vec<usize> = Vec::new();
            if let Some(idxs) = cont_map.get(&current_ptr) {
                candidates.extend(idxs.iter().copied());
            }
            if let Some(idxs) = break_map.get(&current_ptr) {
                candidates.extend(idxs.iter().copied());
            }
            if let Some(idxs) = pre_map.get(&current_ptr) {
                candidates.extend(idxs.iter().copied());
            }
            candidates.sort_unstable();
            candidates.dedup();
            let mut skip_pop = false;
            for &idx in &candidates {
                let snap = &mut loop_snaps[idx];
                if snap.phase1 || snap.mark == 1 {
                    skip_pop = true;
                    break;
                }
                if snap.mark == 0 && snap.cont_ptr == current_ptr && snap.cont_ptr != 0 {
                    snap.mark = 1;
                    current_loop = Some(idx);
                    prev_marked.push(idx);
                }
            }
            if skip_pop {
                continue 'stacknext;
            }

            let mut new_parts = GraphPartQueue::new();
            let next_parts = self.get_next_parts(local_data, &current);
            if let Some(targets) = throw_targets.get(&part_key(&current)) {
                for target in targets {
                    new_parts.push_back(target.clone());
                }
            }
            'loopnext: for next_raw in &next_parts {
                let Some(next) = self.check_part(local_data, Some(&current), next_raw) else {
                    continue;
                };
                if next.borrow().start >= code_size {
                    continue;
                }
                let next_ptr = Rc::as_ptr(&next).cast::<u8>() as usize;
                let blocked = [
                    cont_map.get(&next_ptr),
                    break_map.get(&next_ptr),
                    pre_map.get(&next_ptr),
                ]
                .into_iter()
                .flatten()
                .flatten()
                .any(|&idx| loop_snaps[idx].phase1 || loop_snaps[idx].mark == 1);
                if blocked {
                    continue 'loopnext;
                }
                if !ret_keys.contains(&part_key(&next)) {
                    new_parts.push_back(next);
                }
            }

            for new_part in new_parts.parts() {
                if ret_keys.insert(part_key(new_part)) {
                    ret.push(new_part.clone());
                }
            }
            if let Some(idx) = current_loop
                && loop_snaps[idx].has_break
            {
                new_parts.current_loop = Some(loop_snaps[idx].loop_ref.clone());
            }
            if !new_parts.is_empty() || new_parts.current_loop.is_some() {
                stack.push(new_parts);
            }
        }
        // Write snapshot marks back (legacy scans mutate
        // the shared Loop objects; later walks observe
        // the final marks).
        for snap in &loop_snaps {
            if let Ok(mut borrowed) = snap.loop_ref.try_borrow_mut() {
                borrowed.reachable_mark = snap.mark;
            }
        }
        if memoize {
            self.graphreach_memo_insert(local_data, part, loops, throw_states, stop_parts, ret);
        }
    }
}
