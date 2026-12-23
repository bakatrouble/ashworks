// SPDX-License-Identifier: LGPL-3.0-or-later
//! Setup/walk phases of `get_reachable_parts_stop`
//! (split of `reachable_walk.rs` for the layout
//! limit): key mirrors, loop snapshots, and the
//! stack walk over shared `ReachWalkState`.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use crate::flash::base_local_data::BaseLocalData;
use crate::graph::GraphContext;
use crate::graph::graph_part::{GraphPartRef, part_key};
use crate::graph::graph_part_queue::GraphPartQueue;
use crate::graph::graph_target_item::target_base::{add_path_steps, check_print_budget};
use crate::graph::hooks::hooks_dispatch::{check_part, get_next_parts};
use crate::graph::loop_::LoopRef;
use crate::graph::throw_state::ThrowState;

pub(super) struct LoopSnap {
    pub(super) loop_ref: LoopRef,
    pub(super) phase1: bool,
    pub(super) mark: i32,
    pub(super) cont_ptr: usize,
    pub(super) break_ptr: usize,
    pub(super) pre_ptr: usize,
    pub(super) has_break: bool,
}

/// Key mirrors and loop snapshots threaded through
/// the reachable-parts walk phases.
pub(super) struct ReachWalkState {
    pub(super) code_size: i32,
    pub(super) start_part: GraphPartRef,
    pub(super) ret_keys: HashSet<(i32, i32)>,
    pub(super) stop_keys: HashSet<(i32, i32)>,
    pub(super) throw_targets: HashMap<(i32, i32), Vec<GraphPartRef>>,
    pub(super) loop_snaps: Vec<LoopSnap>,
    pub(super) cont_map: HashMap<usize, Vec<usize>>,
    pub(super) break_map: HashMap<usize, Vec<usize>>,
    pub(super) pre_map: HashMap<usize, Vec<usize>>,
    pub(super) prev_marked: Vec<usize>,
}
pub(super) fn phase_build_reach_setup(
    graph: &mut GraphContext,
    part: &GraphPartRef,
    ret: &[GraphPartRef],
    loops: &[LoopRef],
    throw_states: &[ThrowState],
    stop_parts: &[GraphPartRef],
) -> ReachWalkState {
    let code_size = graph.code.as_ref().map_or(0, |code| code.size());
    let start_part = part.clone();
    // Java `ret`/`stopParts`/`throwingParts` are hash
    // sets; key mirrors keep membership O(1) instead of
    // linear scans per node/edge. `ret` keeps
    // its visit order; mirrors preserve it exactly.
    let ret_keys: HashSet<(i32, i32)> = ret.iter().map(part_key).collect();
    let stop_keys: HashSet<(i32, i32)> = stop_parts.iter().map(part_key).collect();
    let mut throw_targets: HashMap<(i32, i32), Vec<GraphPartRef>> = HashMap::new();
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
    let mut cont_map: HashMap<usize, Vec<usize>> = HashMap::new();
    let mut break_map: HashMap<usize, Vec<usize>> = HashMap::new();
    let mut pre_map: HashMap<usize, Vec<usize>> = HashMap::new();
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
    let prev_marked: Vec<usize> = loop_snaps
        .iter()
        .enumerate()
        .filter(|(_, snap)| snap.mark != 0)
        .map(|(idx, _)| idx)
        .collect();
    ReachWalkState {
        code_size,
        start_part,
        ret_keys,
        stop_keys,
        throw_targets,
        loop_snaps,
        cont_map,
        break_map,
        pre_map,
        prev_marked,
    }
}

pub(super) fn phase_reach_walk(
    graph: &mut GraphContext,
    local_data: &dyn BaseLocalData,
    part: &GraphPartRef,
    ret: &mut Vec<GraphPartRef>,
    st: &mut ReachWalkState,
) {
    let mut queue = GraphPartQueue::new();
    queue.push_back(part.clone());
    let mut walk = ReachWalk {
        graph,
        local_data,
        ret,
        st,
        stack: vec![queue],
    };
    'stacknext: while !walk.stack.is_empty() {
        let head = walk.next_head();
        add_path_steps(1);
        // Abort mid-walk once the print budget is spent:
        // one call can otherwise burn far past
        // the budget between `printGraph` loop-top checks.
        check_print_budget();
        let current = match head {
            ReachHead::Part(part) => part,
            ReachHead::Pop => {
                walk.stack.pop();
                continue 'stacknext;
            }
            ReachHead::Empty => continue 'stacknext,
            ReachHead::Done => break 'stacknext,
        };
        if !Rc::ptr_eq(&current, &walk.st.start_part)
            && walk.st.stop_keys.contains(&part_key(&current))
        {
            continue 'stacknext;
        }
        let current_loop = match walk.scan_candidates(&current) {
            ScanHit::Skip => continue 'stacknext,
            ScanHit::Proceed(idx) => idx,
        };
        let mut new_parts = walk.collect_next_parts(&current);
        for new_part in new_parts.parts() {
            if walk.st.ret_keys.insert(part_key(new_part)) {
                walk.ret.push(new_part.clone());
            }
        }
        if let Some(idx) = current_loop
            && walk.st.loop_snaps[idx].has_break
        {
            new_parts.current_loop = Some(walk.st.loop_snaps[idx].loop_ref.clone());
        }
        if !new_parts.is_empty() || new_parts.current_loop.is_some() {
            walk.stack.push(new_parts);
        }
    }
}

/// Outcome of [`ReachWalk::scan_candidates`].
enum ScanHit {
    Skip,
    Proceed(Option<usize>),
}

/// Head outcome of [`ReachWalk::next_head`].
enum ReachHead {
    Part(GraphPartRef),
    Pop,
    Empty,
    Done,
}

/// Reach-walk state.
struct ReachWalk<'a> {
    graph: &'a mut GraphContext,
    local_data: &'a dyn BaseLocalData,
    ret: &'a mut Vec<GraphPartRef>,
    st: &'a mut ReachWalkState,
    stack: Vec<GraphPartQueue>,
}

impl ReachWalk<'_> {
    /// Advances the top queue (Java `stack.peek_rc()`),
    /// deciding without holding a borrow across the pop.
    fn next_head(&mut self) -> ReachHead {
        let Some(queue) = self.stack.last_mut() else {
            return ReachHead::Done;
        };
        if !queue.is_empty() {
            return queue.pop_front().map_or(ReachHead::Empty, ReachHead::Part);
        }
        if let Some(c_loop) = queue.current_loop.clone() {
            let break_part = c_loop.borrow().loop_break.clone();
            queue.current_loop = None;
            return match break_part {
                Some(break_part) => {
                    if self.st.ret_keys.contains(&part_key(&break_part)) {
                        ReachHead::Empty
                    } else {
                        self.st.ret_keys.insert(part_key(&break_part));
                        self.ret.push(break_part.clone());
                        if let Some(pos) = self
                            .st
                            .loop_snaps
                            .iter()
                            .position(|snap| Rc::ptr_eq(&snap.loop_ref, &c_loop))
                        {
                            self.st.loop_snaps[pos].mark = 2;
                            self.st.prev_marked.push(pos);
                        }
                        ReachHead::Part(break_part)
                    }
                }
                None => ReachHead::Empty,
            };
        }
        ReachHead::Pop
    }

    /// Snapshot scan for `current`: `None` skips the node,
    /// `Some(idx)` is the continue snapshot index.
    fn scan_candidates(&mut self, current: &GraphPartRef) -> ScanHit {
        // Marks reset per node (on the snapshot;
        // frozen loops excluded at entry — see the
        // snapshot note above): only the previous
        // pop's marked snapshots need clearing.
        for &idx in &self.st.prev_marked {
            self.st.loop_snaps[idx].mark = 0;
        }
        self.st.prev_marked.clear();
        let current_ptr = Rc::as_ptr(current).cast::<u8>() as usize;
        let mut current_loop: Option<usize> = None;
        // Snapshots matching this part in any role,
        // in snapshot order (the legacy scan order).
        let mut candidates: Vec<usize> = Vec::new();
        if let Some(idxs) = self.st.cont_map.get(&current_ptr) {
            candidates.extend(idxs.iter().copied());
        }
        if let Some(idxs) = self.st.break_map.get(&current_ptr) {
            candidates.extend(idxs.iter().copied());
        }
        if let Some(idxs) = self.st.pre_map.get(&current_ptr) {
            candidates.extend(idxs.iter().copied());
        }
        candidates.sort_unstable();
        candidates.dedup();
        for &idx in &candidates {
            let snap = &mut self.st.loop_snaps[idx];
            if snap.phase1 || snap.mark == 1 {
                return ScanHit::Skip;
            }
            if snap.mark == 0 && snap.cont_ptr == current_ptr && snap.cont_ptr != 0 {
                snap.mark = 1;
                current_loop = Some(idx);
                self.st.prev_marked.push(idx);
            }
        }
        ScanHit::Proceed(current_loop)
    }

    /// Collects unchecked successors of `current` plus
    /// its throw targets.
    fn collect_next_parts(&mut self, current: &GraphPartRef) -> GraphPartQueue {
        let mut new_parts = GraphPartQueue::new();
        let next_parts = get_next_parts(self.graph, self.local_data, current);
        if let Some(targets) = self.st.throw_targets.get(&part_key(current)) {
            for target in targets {
                new_parts.push_back(target.clone());
            }
        }
        'loopnext: for next_raw in &next_parts {
            let Some(next) = check_part(self.graph, self.local_data, Some(current), next_raw)
            else {
                continue;
            };
            if next.borrow().start >= self.st.code_size {
                continue;
            }
            let next_ptr = Rc::as_ptr(&next).cast::<u8>() as usize;
            let blocked = [
                self.st.cont_map.get(&next_ptr),
                self.st.break_map.get(&next_ptr),
                self.st.pre_map.get(&next_ptr),
            ]
            .into_iter()
            .flatten()
            .flatten()
            .any(|&idx| self.st.loop_snaps[idx].phase1 || self.st.loop_snaps[idx].mark == 1);
            if blocked {
                continue 'loopnext;
            }
            if !self.st.ret_keys.contains(&part_key(&next)) {
                new_parts.push_back(next);
            }
        }
        new_parts
    }
}
