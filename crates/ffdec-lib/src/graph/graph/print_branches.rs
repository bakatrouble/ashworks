// SPDX-License-Identifier: LGPL-3.0-or-later
//! Branch dispatch of `printGraph` (split of `Graph.java`):
//! switch (>2 next parts / switch part) vs. two-way branch
//! selection, plus always-break loop recovery used by the
//! two-way section (see `print_if_branch.rs`).

use std::rc::Rc;

use crate::graph::graph::Graph;
use crate::graph::graph::loop_local_data::LoopLocalData;
use crate::graph::graph::print_state::{PrintCx, PrintState};
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_part::part_key;

/// Back-edge key set by (from, to) part keys.
type EdgeKeySet =
    std::collections::HashSet<((i32, i32), (i32, i32)), crate::graph::fast_hasher::FastBuildHasher>;
use crate::graph::graph_part::reachability::{get_reachable_parts, leads_to};
use crate::graph::loop_::Loop;
use crate::graph::stop_part_kind::StopPartKind;
use crate::graph::translate_stack::TranslateStack;
use crate::ir::print_arena::{StmtList, sl_push, stmt_list_new};
use crate::ir::{Expr, ExprKind, Lit, Stmt};

impl Graph {
    /// Moves branch stack items to commands (Java
    /// `makeAllBranchCommands` hook; base = `makeAllCommands`).
    pub fn base_make_all_branch_commands_cmd(
        &self,
        cx: &mut PrintCx<'_>,
        list: &StmtList,
        stack: &mut TranslateStack,
        _branches_leave_values: bool,
    ) {
        self.make_all_commands_cmd(cx, list, stack);
    }

    /// Branch dispatch after translating a part (Java inline
    /// phases of `printGraph`): switch, two-way, single-next,
    /// or empty-next handling.
    #[expect(
        clippy::too_many_arguments,
        reason = "Java printGraph branch working set, split by phase"
    )]
    pub fn handle_part_branches(
        &mut self,
        cx: &mut PrintCx<'_>,
        state: &mut PrintState,
        stack: &mut TranslateStack,
        part: &GraphPartRef,
        _parent: &Option<GraphPartRef>,
        stop_part: &mut [GraphPartRef],
        stop_part_kind: &mut [StopPartKind],
        current_ret: &mut StmtList,
        ret_local: &mut StmtList,
        expression_stack_join: &mut Option<GraphPartRef>,
        recursion_level: i32,
    ) {
        let next_parts = self.get_next_parts(&*cx.local_data.borrow(), part);
        if next_parts.len() > 2 || self.part_is_switch(part) {
            self.handle_switch_branch(
                cx,
                state,
                stack,
                part,
                &next_parts,
                stop_part,
                stop_part_kind,
                current_ret,
                ret_local,
                recursion_level,
            );
        }
        if state.next_one_part.is_none() && next_parts.len() == 2 && !self.part_is_switch(part) {
            self.handle_if_branch(
                cx,
                state,
                stack,
                part,
                stop_part,
                stop_part_kind,
                current_ret,
                ret_local,
                expression_stack_join,
                recursion_level,
            );
        }
    }

    /// Always-break loop recovery (Java inline phase of the
    /// two-way section, second-pass only): walks predecessors
    /// of the common part looking for branches that cannot
    /// reach it, and restructures them as new loops.
    #[expect(
        clippy::too_many_arguments,
        clippy::cognitive_complexity,
        clippy::too_many_lines,
        clippy::expect_used,
        reason = "Java always-break detection kept whole"
    )]
    pub fn detect_always_break_loops(
        &mut self,
        cx: &mut PrintCx<'_>,
        state: &mut PrintState,
        part: &GraphPartRef,
        nps: &[GraphPartRef],
        next: &mut Option<GraphPartRef>,
        shared_exit: &Option<GraphPartRef>,
        current_ret: &mut StmtList,
        ret_local: &mut StmtList,
        stop_part: &[GraphPartRef],
        stop_part_kind: &[StopPartKind],
        recursion_level: i32,
    ) {
        let Some(code) = self.code.clone() else {
            return;
        };
        let Some(next_part) = next.clone() else {
            return;
        };
        // Membership by part key (`part_eq` semantics):
        // linear Vec scans here are quadratic over the
        // walked region on branch-heavy bodies.
        let mut ig: std::collections::HashSet<
            (i32, i32),
            crate::graph::fast_hasher::FastBuildHasher,
        > = crate::graph::fast_hasher::fast_hash_set();
        let mut back_edges: EdgeKeySet = crate::graph::fast_hasher::fast_hash_set();
        for el in cx.loops.iter() {
            let borrowed = el.borrow();
            if let Some(cont) = &borrowed.loop_continue {
                for be in &borrowed.back_edges {
                    back_edges.insert((part_key(be), part_key(cont)));
                }
            }
            if borrowed.phase == 1 {
                if let Some(cont) = &borrowed.loop_continue {
                    ig.insert(part_key(cont));
                }
                if let Some(brk) = &borrowed.loop_break {
                    ig.insert(part_key(brk));
                }
            }
        }

        let mut stack: Vec<GraphPartRef> = vec![next_part.clone()];
        let mut visited: std::collections::HashSet<
            (i32, i32),
            crate::graph::fast_hasher::FastBuildHasher,
        > = crate::graph::fast_hasher::fast_hash_set();
        let mut part_reachable: Option<crate::graph::graph::reachability_cache::PartBitSet> = None;
        'loops: while let Some(p) = stack.pop() {
            visited.insert(part_key(&p));
            if Rc::ptr_eq(&p, part) {
                continue;
            }
            let refs = p.borrow().refs.clone();
            for r in &refs {
                if back_edges.contains(&(part_key(r), part_key(&p))) {
                    continue;
                }
                if part_reachable.is_none() {
                    // Transitive closure when available
                    //; identical bit set to the
                    // `getReachableParts` walk below.
                    part_reachable = Some(
                        self.closure_reachable_bits(
                            &*cx.local_data.borrow(),
                            part,
                            cx.loops.as_slice(),
                            &*cx.throw_states,
                            true,
                        )
                        .unwrap_or_else(|| {
                            get_reachable_parts(
                                &*cx.local_data.borrow(),
                                self,
                                code.as_ref(),
                                part,
                                cx.loops.as_slice(),
                                &*cx.throw_states,
                                true,
                            )
                        }),
                    );
                }
                let reachable_index = self.get_reachability_part_index(r);
                if !part_reachable
                    .as_ref()
                    .expect("just computed")
                    .get(reachable_index)
                {
                    continue;
                }
                if Rc::ptr_eq(r, part) {
                    continue;
                }
                if ig.contains(&part_key(r)) {
                    continue;
                }
                if visited.contains(&part_key(r)) {
                    continue;
                }
                let r_nexts = self.get_next_parts(&*cx.local_data.borrow(), r);
                for n in &r_nexts {
                    if visited.contains(&part_key(n)) {
                        continue;
                    }
                    if !leads_to(
                        &*cx.local_data.borrow(),
                        self,
                        code.as_ref(),
                        n,
                        &next_part,
                        cx.loops.as_slice(),
                        &*cx.throw_states,
                        true,
                    ) {
                        let mut n2 = self.get_common_part(
                            &*cx.local_data.borrow(),
                            Some(r),
                            &[next_part.clone(), n.clone()],
                            cx.loops.as_slice(),
                            &*cx.throw_states,
                        );
                        let second_pass_goto_target = cx
                            .local_data
                            .borrow()
                            .second_pass_data()
                            .is_some_and(|second| {
                                second.goto_target_ips.contains(&next_part.borrow().start)
                            });
                        if n2.is_none()
                            && !ig.contains(&part_key(&next_part))
                            && !ig.contains(&part_key(n))
                            && second_pass_goto_target
                            && self.is_terminal_exit_part(
                                &*cx.local_data.borrow(),
                                n,
                                &*cx.throw_states,
                            )
                        {
                            n2 = Some(next_part.clone());
                        }
                        if n2.is_none()
                            && let Some(shared) = shared_exit
                            && !ig.contains(&part_key(shared))
                            && leads_to(
                                &*cx.local_data.borrow(),
                                self,
                                code.as_ref(),
                                n,
                                shared,
                                cx.loops.as_slice(),
                                &*cx.throw_states,
                                true,
                            )
                        {
                            n2 = Some(shared.clone());
                        }
                        if let Some(n2_part) = n2
                            && n2_part.borrow().start < code.size()
                        {
                            let el = Loop::new(
                                i64::try_from(cx.loops.len()).unwrap_or(i64::MAX),
                                Some(part.clone()),
                                Some(n2_part.clone()),
                            );
                            el.borrow_mut().phase = 1;
                            cx.loops.push(el.clone());
                            part_reachable = None;
                            ig.insert(part_key(&n2_part));
                            let commands = stmt_list_new();
                            let new_loop_stmt = Stmt::UniversalLoop {
                                cond: vec![Expr::new(ExprKind::Lit(Lit::Bool(true)))],
                                body: Vec::new(),
                                label: None,
                                loop_id: el.borrow().id,
                                line: 0,
                            };
                            sl_push(current_ret, new_loop_stmt.clone());
                            if let Some(current) = &state.current_loop {
                                let loop_data = LoopLocalData::new(
                                    None,
                                    state.is_loop,
                                    state.loop_item.clone(),
                                    current_ret.clone(),
                                    state.li.clone(),
                                    Some(current.clone()),
                                    state.loop_type_found,
                                    state.do_while_candidate,
                                    state.precontinue_commands.clone(),
                                    stop_part.to_vec(),
                                    stop_part_kind.to_vec(),
                                    ret_local.clone(),
                                    state.s_pre_loop.clone(),
                                );
                                self.handle_loop(cx, loop_data, recursion_level);
                                current.borrow_mut().phase = 1;
                            }
                            state.loop_item = Some(new_loop_stmt.clone());
                            state.li = Some(new_loop_stmt);
                            state.loop_type_found = true;
                            state.do_while_candidate = false;
                            state.precontinue_commands = stmt_list_new();
                            state.s_pre_loop = Some(self.create_translate_stack(cx.path));
                            state.current_loop = Some(el);
                            ret_local.clone_from(current_ret);
                            *current_ret = commands;
                            state.is_loop = true;
                            if !ig.contains(&part_key(&next_part)) {
                                stack.clear();
                                stack.push(next_part.clone());
                                visited.clear();
                                continue 'loops;
                            }
                        }
                    }
                }
                stack.push(r.clone());
            }
        }
        let _ = nps;
    }
}
