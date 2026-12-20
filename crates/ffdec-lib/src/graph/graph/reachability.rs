// SPDX-License-Identifier: LGPL-3.0-or-later
//! Reachable/common-part search of `Graph` (split of
//! `Graph.java`): `getReachableParts` both forms,
//! `getNextCommonPart`, `getCommonPart`, `getMostCommonPart`,
//! and the `PartCommon` candidate type.
//!
//! Java `LinkedHashSet<GraphPart>` results are insertion-ordered
//! `Vec<GraphPartRef>` with `(start, end)` membership; Java `==`
//! identity checks on parts are `Rc::ptr_eq`. Java debug-flag
//! `System.err` prints are dropped (flags are constants false).

use std::rc::Rc;

use crate::flash::base_local_data::BaseLocalData;
use crate::graph::graph::Graph;
use crate::graph::graph_part::reachability::leads_to;
use crate::graph::graph_part::{GraphPartRef, contains_part, part_key};
use crate::graph::graph_part_queue::GraphPartQueue;
use crate::graph::loop_::LoopRef;
use crate::graph::throw_state::ThrowState;

fn opt_ptr_eq(a: Option<&GraphPartRef>, b: &GraphPartRef) -> bool {
    a.is_some_and(|part| Rc::ptr_eq(part, b))
}

impl Graph {
    /// Reachable parts from `part` appended to `ret` in visit
    /// order (Java `getReachableParts`).
    pub fn get_reachable_parts(
        &mut self,
        local_data: &dyn BaseLocalData,
        part: &GraphPartRef,
        ret: &mut Vec<GraphPartRef>,
        loops: &[LoopRef],
        throw_states: &[ThrowState],
    ) {
        self.get_reachable_parts_stop(local_data, part, ret, loops, throw_states, &[]);
    }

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
        // Memoized repeat calls (FLEX-257): only for the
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
        // linear scans per node/edge (FLEX-248). `ret` keeps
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
        let mut stack: Vec<GraphPartQueue> = Vec::new();
        let mut queue = GraphPartQueue::new();
        queue.push_back(part.clone());
        stack.push(queue);

        'stacknext: while !stack.is_empty() {
            // Peek the top queue (Java `stack.peek()`), deciding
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
                                if let Ok(mut borrowed) = c_loop.try_borrow_mut() {
                                    borrowed.reachable_mark = 2;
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
            crate::graph::graph_target_item::target_base::add_path_steps(1);
            // Abort mid-walk once the print budget is spent
            // (FLEX-333): one call can otherwise burn far past
            // the budget between `printGraph` loop-top checks.
            crate::graph::graph_target_item::target_base::check_print_budget();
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
            // Enclosing print frames may hold loop borrows
            // across nested walks (Java fields); reset is
            // best-effort (documented deviation).
            for loop_ref in loops {
                if let Ok(mut borrowed) = loop_ref.try_borrow_mut() {
                    borrowed.reachable_mark = 0;
                }
            }

            let mut current_loop: Option<LoopRef> = None;
            for loop_ref in loops {
                let (phase, mark, continue_part, break_part, pre_continue) =
                    match loop_ref.try_borrow() {
                        Ok(borrowed) => (
                            borrowed.phase,
                            borrowed.reachable_mark,
                            borrowed.loop_continue.clone(),
                            borrowed.loop_break.clone(),
                            borrowed.loop_pre_continue.clone(),
                        ),
                        Err(_) => (0, 0, None, None, None),
                    };
                if phase == 1 || mark == 1 {
                    if opt_ptr_eq(continue_part.as_ref(), &current) {
                        continue 'stacknext;
                    }
                    if opt_ptr_eq(break_part.as_ref(), &current) {
                        continue 'stacknext;
                    }
                    if opt_ptr_eq(pre_continue.as_ref(), &current) {
                        continue 'stacknext;
                    }
                }
                if mark == 0 && opt_ptr_eq(continue_part.as_ref(), &current) {
                    if let Ok(mut borrowed) = loop_ref.try_borrow_mut() {
                        borrowed.reachable_mark = 1;
                    }
                    current_loop = Some(loop_ref.clone());
                }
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
                for loop_ref in loops {
                    if let Ok(borrowed) = loop_ref.try_borrow()
                        && (borrowed.phase == 1 || borrowed.reachable_mark == 1)
                        && (opt_ptr_eq(borrowed.loop_continue.as_ref(), &next)
                            || opt_ptr_eq(borrowed.loop_break.as_ref(), &next)
                            || opt_ptr_eq(borrowed.loop_pre_continue.as_ref(), &next))
                    {
                        continue 'loopnext;
                    }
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
            if current_loop
                .as_ref()
                .is_some_and(|l| l.borrow().loop_break.is_some())
            {
                new_parts.current_loop = current_loop;
            }
            if !new_parts.is_empty() || new_parts.current_loop.is_some() {
                stack.push(new_parts);
            }
        }
        if memoize {
            self.graphreach_memo_insert(local_data, part, loops, throw_states, stop_parts, ret);
        }
    }

    /// Common successor of the next parts of `part` (Java
    /// `getNextCommonPart`).
    pub fn get_next_common_part(
        &mut self,
        local_data: &dyn BaseLocalData,
        part: &GraphPartRef,
        loops: &[LoopRef],
        throw_states: &[ThrowState],
    ) -> Option<GraphPartRef> {
        let next_parts = self.get_next_parts(local_data, part);
        self.get_common_part(local_data, Some(part), &next_parts, loops, throw_states)
    }

    /// Common successor of `parts` (Java `getCommonPart`).
    #[expect(
        clippy::cognitive_complexity,
        reason = "Java getCommonPart two-phase search kept whole"
    )]
    pub fn get_common_part(
        &mut self,
        local_data: &dyn BaseLocalData,
        _prev: Option<&GraphPartRef>,
        parts: &[GraphPartRef],
        loops: &[LoopRef],
        throw_states: &[ThrowState],
    ) -> Option<GraphPartRef> {
        if parts.is_empty() {
            return None;
        }
        // Java uses the graph code field directly; a missing code
        // (Java: non-null invariant) yields no common part here.
        let code = self.code.clone()?;
        // Java loopContinues/loopBreaks are ArrayLists here,
        // but the reachable sets below are LinkedHashSets;
        // key sets mirror the Java memberships (FLEX-248).
        let mut loop_continues: Vec<GraphPartRef> = Vec::new();
        let mut loop_breaks: Vec<GraphPartRef> = Vec::new();
        for loop_ref in loops {
            let borrowed = loop_ref.borrow();
            if borrowed.phase == 1 {
                if let Some(part) = &borrowed.loop_continue {
                    loop_continues.push(part.clone());
                }
                if let Some(part) = &borrowed.loop_pre_continue {
                    loop_continues.push(part.clone());
                }
                if let Some(part) = &borrowed.loop_break {
                    loop_breaks.push(part.clone());
                }
            }
        }
        let loop_continue_keys: std::collections::HashSet<(i32, i32)> =
            loop_continues.iter().map(part_key).collect();
        let loop_break_keys: std::collections::HashSet<(i32, i32)> =
            loop_breaks.iter().map(part_key).collect();

        for p in parts {
            if loop_continue_keys.contains(&part_key(p)) {
                break;
            }
            if loop_break_keys.contains(&part_key(p)) {
                break;
            }
            let mut common = true;
            for q in parts {
                if Rc::ptr_eq(q, p) {
                    continue;
                }
                if !leads_to(
                    local_data,
                    self,
                    code.as_ref(),
                    q,
                    p,
                    loops,
                    throw_states,
                    false,
                ) {
                    common = false;
                    break;
                }
            }
            if common {
                return Some(p.clone());
            }
        }

        let mut reachable: Vec<Vec<GraphPartRef>> = Vec::new();
        for p in parts {
            let mut r1: Vec<GraphPartRef> = Vec::new();
            self.get_reachable_parts(local_data, p, &mut r1, loops, throw_states);
            if !contains_part(&r1, p) {
                r1.push(p.clone());
            }
            reachable.push(r1);
        }
        let reachable_keys: Vec<std::collections::HashSet<(i32, i32)>> = reachable
            .iter()
            .map(|r| r.iter().map(part_key).collect())
            .collect();
        let first = &reachable[0];
        for p in first.clone() {
            let p_key = part_key(&p);
            let common = reachable_keys.iter().all(|keys| keys.contains(&p_key));
            if common {
                if loop_continue_keys.contains(&p_key) {
                    return None;
                }
                if loop_break_keys.contains(&p_key) {
                    return None;
                }
                return Some(p);
            }
        }
        None
    }
}
