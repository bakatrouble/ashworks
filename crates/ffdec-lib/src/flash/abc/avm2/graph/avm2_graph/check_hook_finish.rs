// SPDX-License-Identifier: LGPL-3.0-or-later
//! Collect/linear/finish phases of `check_impl`
//! (split for the layout limit).

use crate::flash::abc::avm2::graph::avm2_graph::check_collect::CollectCaseBodiesInputs;
use crate::flash::abc::avm2::instructions::avm2_instructions;
use crate::graph::graph::GraphContext;
use crate::graph::graph::graph_hooks_base::part_is_loop_cont_bre_pre;
use crate::graph::graph::handle_switch::{SwitchInputs, handle_switch};
use crate::graph::graph::hooks::make_all_commands_stmt;
use crate::graph::graph::print_graph::print_graph_with_cx;
use crate::graph::graph::print_inputs::PrintGraphInnerInputs;
use crate::graph::graph::print_state::PrintCx;
use crate::graph::graph_part::reachability::{LeadsToInputs, leads_to};
use crate::graph::graph_part::{GraphPartRef, part_eq};
use crate::graph::graph_source::GraphSource;
use crate::graph::stop_part_kind::StopPartKind;
use crate::graph::translate_stack::TranslateStack;
use crate::ir::print_arena::{StmtList, sl_extend_plain, sl_snapshot, sl_take_items};
use crate::ir::{Expr, ExprKind, ExprRef, Stmt};

use super::Avm2Graph;
use super::check_sides::{opt_graph_part_eq, strict_sides};

impl Avm2Graph {
    /// Collect phase of [`Self::check_impl`]; `None`
    /// aborts the check.
    pub(super) fn check_impl_collect(
        &self,
        graph: &mut GraphContext,
        cx: &mut PrintCx<'_>,
        code: &std::rc::Rc<dyn GraphSource>,
        stack: &mut TranslateStack,
        part: &GraphPartRef,
        output: &StmtList,
    ) -> Option<CheckCollected> {
        let next_len = part.borrow().next_parts.len();
        if next_len != 2 || stack.is_empty() {
            return None;
        }
        let ld = cx.inputs.ir_ld();
        let dialect = cx.inputs.dialect();
        let peek_is_strict = {
            let peeked = stack.peek_ir(&ld.shared, &ld.state, dialect)?;
            matches!(
                peeked.kind,
                ExprKind::Binary {
                    op: crate::ir::BinOp::StrictEq | crate::ir::BinOp::StrictNeq,
                    ..
                }
            )
        };
        if !peek_is_strict {
            return None;
        }
        let switched_object: Option<ExprRef> = {
            let borrowed = output.borrow();
            match borrowed.items().last() {
                Some(Stmt::AssignLocal { value, .. }) => value.clone(),
                _ => None,
            }
        };

        let first_set = stack.pop_ir(&ld.shared, &ld.state, dialect)?;
        let (first_left, first_right) = strict_sides(&first_set)?;
        let mut case_values_left: Vec<ExprRef> = vec![first_left];
        let mut case_values_right: Vec<ExprRef> = vec![first_right];
        let mut outs: Vec<Vec<Stmt>> = vec![Vec::new()];

        let orig_part = part.clone();
        let part = part.clone();
        let mut case_body_parts: Vec<GraphPartRef> = Vec::new();
        let end_opcode = self.opcode_at(part.borrow().end);
        let branch_num: usize;
        if end_opcode == Some(avm2_instructions::IfStrictNe) {
            branch_num = 0;
            case_body_parts.push(part.borrow().next_parts[1].clone());
        } else {
            branch_num = 1;
            case_body_parts.push(part.borrow().next_parts[0].clone());
        }
        let cnt: i32 = 1;
        let index_switch_part = self.get_index_lookup_switch_target(&case_body_parts[0]);
        let index_bodies_linear = index_switch_part.is_some();

        let collected = self.collect_case_bodies(
            graph,
            cx,
            stack,
            std::mem::take(&mut outs),
            cnt,
            &CollectCaseBodiesInputs {
                code,
                part: &part,
                branch_num,
                case_body_parts: std::mem::take(&mut case_body_parts),
                index_switch_part: index_switch_part.as_ref(),
                index_bodies_linear,
                case_values_left: std::mem::take(&mut case_values_left),
                case_values_right: std::mem::take(&mut case_values_right),
            },
        );
        Some(CheckCollected {
            first_set,
            case_values_left: collected.case_values_left,
            case_values_right: collected.case_values_right,
            outs: collected.outs,
            orig_part,
            part: collected.part,
            case_body_parts: collected.case_body_parts,
            branch_num: collected.branch_num,
            cnt: collected.cnt,
            index_switch_part,
            index_bodies_linear: collected.index_bodies_linear,
            switched_object,
        })
    }

    /// Linear-lookupswitch abort probe of
    /// [`Self::check_impl`]; `true` aborts.
    pub(super) fn check_impl_linear(
        &self,
        cx: &PrintCx<'_>,
        branch_num: usize,
        case_body_parts: &[GraphPartRef],
        index_switch_part: Option<&GraphPartRef>,
        index_bodies_linear: bool,
        part: &GraphPartRef,
    ) -> bool {
        // Non-integer switches first use strict comparisons
        // to select an index and then dispatch through a
        // shared lookupswitch.
        let lookup_switch_part = self.get_linear_lookup_switch_target(&case_body_parts[0]);
        let simple_index_selection = cx.output.loops.is_empty()
            && cx.inputs.throw_states.is_empty()
            && index_bodies_linear
            && part
                .borrow()
                .next_parts
                .get(branch_num)
                .is_some_and(|next| {
                    opt_graph_part_eq(
                        self.get_index_lookup_switch_target(next).as_ref(),
                        index_switch_part,
                    )
                });
        if let Some(lookup_part) = &lookup_switch_part
            && !simple_index_selection
        {
            let mut all_linear = true;
            for case_body_part in case_body_parts {
                if !self
                    .get_linear_lookup_switch_target(case_body_part)
                    .is_some_and(|found| part_eq(&found, lookup_part))
                {
                    all_linear = false;
                    break;
                }
            }
            if all_linear
                && part
                    .borrow()
                    .next_parts
                    .get(branch_num)
                    .is_some_and(|next| self.all_paths_reach_lookup_switch(next, lookup_part))
            {
                return true;
            }
        }
        false
    }

    /// If-shape probe of [`Self::check_impl`].
    pub(super) fn check_impl_is_if(
        graph: &mut GraphContext,
        cx: &mut PrintCx<'_>,
        code: &dyn GraphSource,
        orig_part: &GraphPartRef,
        part: &GraphPartRef,
        second_body: &GraphPartRef,
    ) -> bool {
        let mut is_if = false;
        for reference in part.borrow().refs.clone() {
            if !part_eq(&reference, orig_part) {
                let borrowed = cx.inputs.local_data.borrow();
                if !leads_to(LeadsToInputs {
                    local_data: &*borrowed,
                    gr: graph,
                    code,
                    from: orig_part,
                    part: &reference,
                    loops: cx.output.loops,
                    throw_states: cx.inputs.throw_states,
                    first_can_be_loop_continue: false,
                }) {
                    is_if = true;
                    break;
                }
            }
        }
        if !is_if {
            for reference in second_body.borrow().refs.clone() {
                if !part_eq(&reference, orig_part) {
                    let borrowed = cx.inputs.local_data.borrow();
                    if !leads_to(LeadsToInputs {
                        local_data: &*borrowed,
                        gr: graph,
                        code,
                        from: orig_part,
                        part: &reference,
                        loops: cx.output.loops,
                        throw_states: cx.inputs.throw_states,
                        first_can_be_loop_continue: false,
                    }) {
                        is_if = true;
                        break;
                    }
                }
            }
        }
        is_if
    }

    /// Switch-install tail of [`Self::check_impl`].
    pub(super) fn check_impl_finish(
        &self,
        graph: &mut GraphContext,
        cx: &mut PrintCx<'_>,
        stack: &mut TranslateStack,
        case_body_parts: &[GraphPartRef],
        inputs: &CheckFinishInputs<'_>,
    ) -> Vec<Stmt> {
        let code = inputs.code;
        let part = inputs.part;
        let branch_num = inputs.branch_num;
        let stop_part = inputs.stop_part;
        let stop_part_kind = inputs.stop_part_kind;
        let output = inputs.output;
        let switched_object = inputs.switched_object.clone();
        let case_values_map = inputs.case_values_map;

        let next_part = part.borrow().next_parts[branch_num].clone();
        let mut default_part = next_part;
        let default_is_jump = {
            let start = default_part.borrow().start;
            start < code.size() && self.opcode_at(start) == Some(avm2_instructions::Jump)
        };
        if default_is_jump
            && default_part.borrow().refs.len() == 1
            && !part_is_loop_cont_bre_pre(
                graph,
                &default_part,
                cx.output.loops,
                cx.inputs.throw_states,
            )
        {
            let next_part = default_part.borrow().next_parts.first().cloned();
            if let Some(next) = next_part {
                default_part = next;
            }
        }

        // makeAllCommands(output, stack)
        {
            let mut items = sl_take_items(output);
            make_all_commands_stmt(graph, cx, &mut items, stack);
            sl_extend_plain(output, items);
        }
        let (switch_stmt, next_ref, ti_ref) = handle_switch(
            graph,
            cx,
            switched_object.unwrap_or_else(|| {
                Expr::new(ExprKind::Opaque {
                    name: std::rc::Rc::from("AnyItem"),
                    rendered: std::rc::Rc::from(""),
                    prec: 0,
                })
            }),
            stack,
            &SwitchInputs {
                stop_part,
                stop_part_kind,
                case_values_map,
                default_part: &default_part,
                case_body_parts_in: case_body_parts,
                recursion_level: 0,
            },
        );
        let mut ret_items: Vec<Stmt> = sl_snapshot(output);
        ret_items.push(switch_stmt);
        if let Some(next_part) = next_ref {
            if let Some(ti_item) = ti_ref {
                ret_items.push(ti_item);
            } else {
                let ret_cell = print_graph_with_cx(
                    graph,
                    cx,
                    stack,
                    &PrintGraphInnerInputs {
                        parent_in: None,
                        part_in: Some(next_part),
                        stop_part_in: Some(stop_part.to_vec()),
                        stop_part_kind_in: Some(stop_part_kind.to_vec()),
                        ret_in: None,
                        recursion_level: 0,
                    },
                );
                ret_items.extend(sl_take_items(&ret_cell));
            }
        }
        ret_items
    }
}

/// Arguments for [`Avm2Graph::check_impl_finish`].
/// Read-only inputs of [`check_impl_finish`].
pub(super) struct CheckFinishInputs<'a> {
    pub(super) code: &'a std::rc::Rc<dyn GraphSource>,
    pub(super) part: &'a GraphPartRef,
    pub(super) branch_num: usize,
    pub(super) stop_part: &'a [GraphPartRef],
    pub(super) stop_part_kind: &'a [StopPartKind],
    pub(super) output: &'a StmtList,
    pub(super) switched_object: Option<ExprRef>,
    pub(super) case_values_map: &'a [ExprRef],
}

/// Collected bundle of [`Avm2Graph::check_impl_collect`].
pub(super) struct CheckCollected {
    pub(super) first_set: ExprRef,
    pub(super) case_values_left: Vec<ExprRef>,
    pub(super) case_values_right: Vec<ExprRef>,
    pub(super) outs: Vec<Vec<Stmt>>,
    pub(super) orig_part: GraphPartRef,
    pub(super) part: GraphPartRef,
    pub(super) case_body_parts: Vec<GraphPartRef>,
    pub(super) branch_num: usize,
    pub(super) cnt: i32,
    pub(super) index_switch_part: Option<GraphPartRef>,
    pub(super) index_bodies_linear: bool,
    pub(super) switched_object: Option<ExprRef>,
}
