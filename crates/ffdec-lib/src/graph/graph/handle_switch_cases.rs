// SPDX-License-Identifier: LGPL-3.0-or-later
//! Switch case ordering and per-case printing of
//! `handleSwitch` (split of `Graph.java`).

use std::rc::Rc;

use crate::flash::base_local_data::BaseLocalData;
use crate::graph::graph::Graph;
use crate::graph::graph::cmd_list::{cmd_is_empty, cmd_last, cmd_push, cmd_take_items};
use crate::graph::graph::handle_switch::unique_parts;
use crate::graph::graph::print_state::PrintCx;
use crate::graph::graph_part::reachability::leads_to;
use crate::graph::graph_part::{GraphPartRef, contains_part, part_eq};
use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::loop_::LoopRef;
use crate::graph::model::break_item::BreakItem;
use crate::graph::model::continue_item::ContinueItem;
use crate::graph::model::exit_item::is_exit_item;
use crate::graph::model::goto_item::GotoItem;
use crate::graph::model::script_end_item::ScriptEndItem;
use crate::graph::stop_part_kind::StopPartKind;
use crate::graph::throw_state::ThrowState;
use crate::graph::translate_stack::TranslateStack;

impl Graph {
    /// Sorts case bodies by leadsTo (Java loopi phase).
    pub(crate) fn sort_switch_case_bodies(
        &mut self,
        cx: &mut PrintCx<'_>,
        case_bodies: &mut Vec<GraphPartRef>,
        break_part: Option<&GraphPartRef>,
        cases_reaching_tail: Option<&Vec<GraphPartRef>>,
        independent_cases: bool,
    ) {
        // Sort bodies by leadsTo (Java loopi phase).
        if !independent_cases {
            let mut i = 0;
            while i < case_bodies.len() {
                let mut advance = true;
                'inner: for j in (i + 1)..case_bodies.len() {
                    let b = case_bodies[i].clone();
                    let b2 = case_bodies[j].clone();
                    if self.switch_case_leads_to(
                        &*cx.local_data.borrow(),
                        &b2,
                        &b,
                        break_part,
                        cases_reaching_tail.map(Vec::as_slice),
                        cx.loops.as_slice(),
                        &*cx.throw_states,
                    ) {
                        if self.switch_case_leads_to(
                            &*cx.local_data.borrow(),
                            &b,
                            &b2,
                            break_part,
                            cases_reaching_tail.map(Vec::as_slice),
                            cx.loops.as_slice(),
                            &*cx.throw_states,
                        ) {
                            continue;
                        }
                        case_bodies.remove(j);
                        case_bodies.insert(i, b2);
                        advance = false;
                        break 'inner;
                    } else if j > i + 1
                        && self.switch_case_leads_to(
                            &*cx.local_data.borrow(),
                            &b,
                            &b2,
                            break_part,
                            cases_reaching_tail.map(Vec::as_slice),
                            cx.loops.as_slice(),
                            &*cx.throw_states,
                        )
                    {
                        case_bodies.remove(j);
                        case_bodies.insert(i + 1, b2);
                        break 'inner;
                    }
                }
                if advance {
                    i += 1;
                }
            }
        }
    }

    /// Prints each case body (Java per-case phase of
    /// `handleSwitch`).
    #[allow(clippy::too_many_arguments, reason = "Java handleSwitch locals")]
    pub(crate) fn print_switch_case_commands(
        &mut self,
        cx: &mut PrintCx<'_>,
        case_bodies: &[GraphPartRef],
        break_part: Option<&GraphPartRef>,
        cases_reaching_tail: Option<&Vec<GraphPartRef>>,
        independent_cases: bool,
        stop_part: &[GraphPartRef],
        stop_part_kind: &[StopPartKind],
        stack: &mut TranslateStack,
        current_loop: &LoopRef,
        local_line_start: Option<&Rc<dyn GraphSourceItem>>,
    ) -> Vec<Vec<Box<dyn GraphTargetItem>>> {
        let mut case_commands: Vec<Vec<Box<dyn GraphTargetItem>>> = Vec::new();
        for i in 0..case_bodies.len() {
            let mut will_have_break = false;
            if i + 1 < case_bodies.len()
                && (independent_cases
                    || !self.switch_case_leads_to(
                        &*cx.local_data.borrow(),
                        &case_bodies[i].clone(),
                        &case_bodies[i + 1].clone(),
                        break_part,
                        cases_reaching_tail.map(Vec::as_slice),
                        cx.loops.as_slice(),
                        &*cx.throw_states,
                    ))
            {
                will_have_break = true;
            }
            let mut stop2x = stop_part.to_vec();
            let mut kinds2x = stop_part_kind.to_vec();
            if !independent_cases {
                for b in case_bodies {
                    if !Rc::ptr_eq(b, &case_bodies[i]) {
                        stop2x.push(b.clone());
                        kinds2x.push(StopPartKind::Other);
                    }
                }
            }
            if let Some(break_part_ref) = break_part {
                stop2x.push((*break_part_ref).clone());
                kinds2x.push(StopPartKind::Other);
            }
            let mut sub_stack = stack.clone();
            // Java uses the convenience printGraph overload here
            // (recursion level resets to 0) and passes
            // prepareBranchLocalData(localData) (Graph.java:6742),
            // so each case gets its own local scope stack copy.
            let branch_data = self.prepare_branch_local_data(cx.local_data);
            let mut branch_cx = PrintCx {
                has_empty_stack_pops: cx.has_empty_stack_pops,
                found_gotos: &mut *cx.found_gotos,
                part_codes: &mut *cx.part_codes,
                part_code_pos: &mut *cx.part_code_pos,
                visited: &mut *cx.visited,
                local_data: &branch_data,
                all_parts: cx.all_parts,
                loops: &mut *cx.loops,
                throw_states: &mut *cx.throw_states,
                static_operation: cx.static_operation,
                path: cx.path,
            };
            let commands_cell = self.print_graph(
                &mut branch_cx,
                &mut sub_stack,
                None,
                Some(case_bodies[i].clone()),
                Some(stop2x),
                Some(kinds2x),
                None,
                0,
            );
            if will_have_break
                && !cmd_is_empty(&commands_cell)
                && let Some(last) = cmd_last(&commands_cell)
            {
                let last_is_control = last.as_any().downcast_ref::<ContinueItem>().is_some()
                    || last.as_any().downcast_ref::<BreakItem>().is_some()
                    || last.as_any().downcast_ref::<GotoItem>().is_some()
                    || last.as_any().downcast_ref::<ScriptEndItem>().is_some()
                    || is_exit_item(last.as_ref());
                if !last_is_control {
                    cmd_push(
                        &commands_cell,
                        Box::new(BreakItem::new(
                            self.dialect.clone(),
                            None,
                            local_line_start.cloned(),
                            current_loop.borrow().id,
                        )),
                    );
                }
            }
            self.make_all_commands_cmd(&commands_cell, &mut sub_stack);
            case_commands.push(cmd_take_items(&commands_cell));
        }
        case_commands
    }

    /// Merges single-break case runs (Java trailing
    /// phase of `handleSwitch`).
    pub(crate) fn merge_single_break_case_runs(
        case_commands: &mut [Vec<Box<dyn GraphTargetItem>>],
        loop_id: i64,
    ) {
        // Merge single-break case runs (Java trailing phase).
        for i in 0..case_commands.len() {
            let single_break = case_commands[i].len() == 1
                && case_commands[i][0]
                    .as_any()
                    .downcast_ref::<BreakItem>()
                    .is_some_and(|br| br.loop_id == loop_id);
            if single_break {
                for j in (i + 1)..case_commands.len() {
                    let next_single = case_commands[j].len() == 1
                        && case_commands[j][0]
                            .as_any()
                            .downcast_ref::<BreakItem>()
                            .is_some_and(|br| br.loop_id == loop_id);
                    if next_single {
                        case_commands[j - 1].remove(0);
                    } else {
                        break;
                    }
                }
            }
        }
    }

    /// Java `haveIndependentSwitchCases`.
    pub(crate) fn have_independent_switch_cases(
        &self,
        local_data: &dyn BaseLocalData,
        cases: &[GraphPartRef],
        shared_tail: Option<&GraphPartRef>,
        throw_states: &[ThrowState],
    ) -> bool {
        if !throw_states.is_empty() {
            return false;
        }
        let mut entries = unique_parts(cases);
        if let Some(shared) = shared_tail
            && contains_part(&entries, shared)
            && !cases.iter().any(|entry| Rc::ptr_eq(entry, shared))
        {
            return false;
        }
        let mut visited: Vec<GraphPartRef> = entries.clone();
        let mut pending: Vec<GraphPartRef> = entries.clone();
        if let Some(shared) = shared_tail
            && let Some(pos) = entries.iter().position(|known| part_eq(known, shared))
        {
            entries.remove(pos);
        }
        while let Some(part) = pending.pop() {
            let checked = self.check_part(local_data, None, &part);
            if !checked.is_some_and(|checked_part| Rc::ptr_eq(&checked_part, &part)) {
                return false;
            }
            for next in part.borrow().next_parts.clone() {
                if contains_part(&entries, &next) {
                    return false;
                }
                if !contains_part(&visited, &next) {
                    visited.push(next.clone());
                    pending.push(next);
                }
            }
        }
        true
    }

    /// Java `switchCaseLeadsTo`.
    #[allow(
        clippy::too_many_arguments,
        reason = "Java switchCaseLeadsTo signature"
    )]
    pub(crate) fn switch_case_leads_to(
        &mut self,
        local_data: &dyn BaseLocalData,
        from: &GraphPartRef,
        to: &GraphPartRef,
        shared_tail: Option<&GraphPartRef>,
        cases_reaching_tail: Option<&[GraphPartRef]>,
        loops: &[LoopRef],
        throw_states: &[ThrowState],
    ) -> bool {
        if let Some(reaching) = cases_reaching_tail {
            return shared_tail.is_some_and(|shared| Rc::ptr_eq(to, shared))
                && contains_part(reaching, from);
        }
        let Some(code) = self.code.clone() else {
            return false;
        };
        leads_to(
            local_data,
            self,
            code.as_ref(),
            from,
            to,
            loops,
            throw_states,
            false,
        )
    }
}
