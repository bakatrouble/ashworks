// SPDX-License-Identifier: LGPL-3.0-or-later
//! `handleSwitch` of `Graph` (split of `Graph.java`):
//! per-case translation via `printGraph`, break-part
//! detection, and case-body ordering.
//!
//! Deviations: Java `Reference<GraphPart>`/`Reference<GraphTargetItem>`
//! out-params become return values; the convenience
//! `printGraph` overload resets recursion level to 0, as in
//! Java; a null break part is not appended to
//! `switchBreaks` (Rust list holds non-null parts).

use std::rc::Rc;

use crate::graph::graph::GraphContext;
use crate::graph::graph::print_state::PrintCx;
use crate::graph::graph_part::reachability::leads_to;
use crate::graph::graph_part::{GraphPartRef, contains_part, part_eq};
use crate::graph::loop_::Loop;
use crate::graph::loop_::LoopRef;
use crate::graph::stop_part_kind::StopPartKind;
use crate::graph::throw_state::ThrowState;
use crate::graph::translate_stack::TranslateStack;
use crate::ir::process_switches::fix_switch_end;
use crate::ir::{Expr, ExprKind, ExprRef, Stmt, SwitchCase};

pub(crate) fn unique_parts(parts: &[GraphPartRef]) -> Vec<GraphPartRef> {
    let mut ret: Vec<GraphPartRef> = Vec::new();
    for part in parts {
        if !contains_part(&ret, part) {
            ret.push(part.clone());
        }
    }
    ret
}

impl GraphContext {
    /// Shared tail of independent switch cases (Java
    /// `getIndependentSwitchCaseTail` hook; base null).
    pub fn base_get_independent_switch_case_tail(
        &self,
        _cases: &[GraphPartRef],
        _loops: &[LoopRef],
        _throw_states: &[ThrowState],
    ) -> Option<GraphPartRef> {
        None
    }

    /// Handles a switch statement (Java `handleSwitch`).
    /// Returns the switch item, the continuation part, and
    /// the checkLoop item for the continuation (Java
    /// `nextRef`/`tiRef` out-params).
    #[expect(
        clippy::too_many_arguments,
        clippy::cognitive_complexity,
        clippy::too_many_lines,
        reason = "mirrors the Java handleSwitch signature and phases"
    )]
    pub fn handle_switch(
        &mut self,
        cx: &mut PrintCx<'_>,
        switched_object: ExprRef,
        stack: &mut TranslateStack,
        stop_part: &[GraphPartRef],
        stop_part_kind: &[StopPartKind],
        case_values_map: &[ExprRef],
        default_part: &GraphPartRef,
        case_body_parts_in: &[GraphPartRef],
        recursion_level: i32,
    ) -> (Stmt, Option<GraphPartRef>, Option<Stmt>) {
        // Java dereferences the code field throughout; a graph
        // without code yields an empty switch (documented).
        let Some(code) = self.code.clone() else {
            return (
                Stmt::Switch {
                    scrutinee: switched_object,
                    cases: Vec::new(),
                    label: None,
                    loop_id: 0,
                    additional_default_position: -1,
                    additional_default_values: Vec::new(),
                },
                None,
                None,
            );
        };
        let local_line_start = cx.local_data.borrow().line_start_instruction();
        let mut case_body_parts = case_body_parts_in.to_vec();
        let mut case_values_map: Vec<ExprRef> = case_values_map.to_vec();
        let mut all_case_bodies = case_body_parts.clone();
        all_case_bodies.push(default_part.clone());

        let mut terminal_cases = cx.throw_states.is_empty();
        if terminal_cases {
            for case_part in &all_case_bodies {
                let identity = self
                    .check_part(&*cx.local_data.borrow(), None, case_part)
                    .is_some_and(|checked| Rc::ptr_eq(&checked, case_part));
                if !case_part.borrow().next_parts.is_empty() || !identity {
                    terminal_cases = false;
                    break;
                }
            }
        }
        let independent_case_tail = self.get_independent_switch_case_tail(
            &all_case_bodies,
            cx.loops.as_slice(),
            &*cx.throw_states,
        );
        let independent_cases = terminal_cases || independent_case_tail.is_some();
        let mut has_default = case_values_map
            .iter()
            .any(|value| matches!(value.kind, ExprKind::Default));

        if !has_default {
            for i in (0..case_body_parts.len()).rev() {
                if Rc::ptr_eq(&case_body_parts[i], default_part) {
                    case_values_map.insert(i + 1, Expr::new(ExprKind::Default));
                    case_body_parts.insert(i + 1, default_part.clone());
                    has_default = true;
                    break;
                }
            }
        }
        if !has_default && !independent_cases {
            for i in (0..case_body_parts.len()).rev() {
                if leads_to(
                    &*cx.local_data.borrow(),
                    self,
                    code.as_ref(),
                    &case_body_parts[i],
                    default_part,
                    cx.loops.as_slice(),
                    &*cx.throw_states,
                    false,
                ) {
                    case_values_map.insert(i + 1, Expr::new(ExprKind::Default));
                    case_body_parts.insert(i + 1, default_part.clone());
                    has_default = true;
                    break;
                }
            }
        }
        if !has_default && !independent_cases {
            for i in 0..case_body_parts.len() {
                if leads_to(
                    &*cx.local_data.borrow(),
                    self,
                    code.as_ref(),
                    default_part,
                    &case_body_parts[i],
                    cx.loops.as_slice(),
                    &*cx.throw_states,
                    false,
                ) {
                    case_values_map.insert(i, Expr::new(ExprKind::Default));
                    case_body_parts.insert(i, default_part.clone());
                    has_default = true;
                    break;
                }
            }
        }
        if !has_default {
            case_values_map.push(Expr::new(ExprKind::Default));
            case_body_parts.push(default_part.clone());
        }

        let case_entries = unique_parts(&case_body_parts);
        let mut break_part = if let Some(tail) = &independent_case_tail {
            Some(tail.clone())
        } else if terminal_cases {
            None
        } else {
            self.get_most_common_part_inner(
                &*cx.local_data.borrow(),
                &case_body_parts,
                cx.loops.as_slice(),
                &*cx.throw_states,
                &case_entries,
            )
        };
        if let Some(break_candidate) = &break_part
            && self.is_part_return_only(break_candidate)
        {
            let mut continuing_cases = unique_parts(&case_body_parts);
            let case_count = continuing_cases.len();
            continuing_cases.retain(|part| !self.is_part_return_only(part));
            if continuing_cases.len() > 1
                && continuing_cases.len() < case_count
                && let Some(shared_tail) = self.get_most_common_part_inner(
                    &*cx.local_data.borrow(),
                    &continuing_cases,
                    cx.loops.as_slice(),
                    &*cx.throw_states,
                    &case_entries,
                )
            {
                break_part = Some(shared_tail);
            }
        }

        let next = break_part.clone();

        let current_loop = Loop::new(
            i64::try_from(cx.loops.len()).unwrap_or(i64::MAX),
            None,
            next.clone(),
        );
        current_loop.borrow_mut().phase = 1;
        cx.loops.push(current_loop.clone());

        let mut case_bodies = unique_parts(&case_body_parts);
        let mut cases_reaching_tail: Option<Vec<GraphPartRef>> = None;
        if !independent_cases
            && case_bodies.len() > 1
            && self.have_independent_switch_cases(
                &*cx.local_data.borrow(),
                &case_bodies,
                break_part.as_ref(),
                &*cx.throw_states,
            )
        {
            let mut reaching: Vec<GraphPartRef> = Vec::new();
            if let Some(break_part_ref) = &break_part
                && contains_part(&case_bodies, break_part_ref)
            {
                for entry in &case_bodies {
                    if !Rc::ptr_eq(entry, break_part_ref)
                        && leads_to(
                            &*cx.local_data.borrow(),
                            self,
                            code.as_ref(),
                            entry,
                            break_part_ref,
                            cx.loops.as_slice(),
                            &*cx.throw_states,
                            false,
                        )
                    {
                        reaching.push(entry.clone());
                    }
                }
            }
            cases_reaching_tail = Some(reaching);
        }

        self.sort_switch_case_bodies(
            cx,
            &mut case_bodies,
            break_part.as_ref(),
            cases_reaching_tail.as_ref(),
            independent_cases,
        );
        let mut values_mapping: Vec<i32> = Vec::new();
        for cur in &case_body_parts {
            let mapped = case_bodies
                .iter()
                .position(|known| part_eq(known, cur))
                .unwrap_or(0);
            values_mapping.push(i32::try_from(mapped).unwrap_or(i32::MAX));
        }

        let mut case_commands = self.print_switch_case_commands(
            cx,
            &case_bodies,
            break_part.as_ref(),
            cases_reaching_tail.as_ref(),
            independent_cases,
            stop_part,
            stop_part_kind,
            stack,
            &current_loop,
            local_line_start.as_ref(),
        );
        Self::merge_single_break_case_runs(&mut case_commands, current_loop.borrow().id);

        let switch_cases: Vec<GraphPartRef> = values_mapping
            .iter()
            .filter_map(|index| {
                usize::try_from(*index)
                    .ok()
                    .and_then(|idx| case_bodies.get(idx).cloned())
            })
            .collect();
        {
            let mut local_borrowed = cx.local_data.borrow_mut();
            local_borrowed.add_switch_case(switch_cases);
            local_borrowed.add_switch_break(break_part.clone());
        }

        current_loop.borrow_mut().phase = 2;
        let ti = next.as_ref().and_then(|next_part| {
            self.check_loop(
                &[],
                next_part,
                stop_part,
                cx.loops.as_slice(),
                &*cx.throw_states,
            )
        });

        let loop_id = current_loop.borrow().id;
        let mut cases: Vec<SwitchCase> = case_commands
            .into_iter()
            .enumerate()
            .map(|(case_index, body)| {
                let values: Vec<ExprRef> = case_values_map
                    .iter()
                    .zip(&values_mapping)
                    .filter(|(_, mapped)| **mapped == i32::try_from(case_index).unwrap_or(-1))
                    .map(|(value, _)| value.clone())
                    .collect();
                SwitchCase { values, body }
            })
            .collect();
        fix_switch_end(&mut cases, loop_id);
        let ret = Stmt::Switch {
            scrutinee: switched_object,
            cases,
            label: None,
            loop_id,
            additional_default_position: -1,
            additional_default_values: Vec::new(),
        };
        let _ = recursion_level;
        (ret, next, ti)
    }
}
