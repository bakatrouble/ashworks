// SPDX-License-Identifier: LGPL-3.0-or-later
//! Case-body collection split of the `check` hook:
//! walks chained strict-equality dispatches from
//! `AVM2Graph.check` (Java collect loop).

use crate::flash::abc::avm2::instructions::avm2_instructions;
use crate::graph::graph::GraphContext;
use crate::graph::graph::print_state::PrintCx;
use crate::graph::graph_part::reachability::LeadsToInputs;
use crate::graph::graph_part::{GraphPartRef, contains_part, part_eq};
use crate::graph::graph_source::GraphSource;
use crate::graph::translate_stack::TranslateStack;
use crate::ir::ops::BinOp;
use crate::ir::{ExprKind, ExprRef, Stmt};

use super::Avm2Graph;
use super::check_sides::{StrictSides, opt_graph_part_eq, strict_sides};
use crate::graph::graph::translate_part::translate_part_get_stack_with_output_ir;
use crate::graph::graph_part::reachability::leads_to;

/// Collected dispatch-chain state (Java `check`
/// locals threaded through the collect loop).
pub(super) struct CollectState {
    /// Final dispatch part.
    pub(super) part: GraphPartRef,
    /// Branch number at the final part.
    pub(super) branch_num: usize,
    /// Case count.
    pub(super) cnt: i32,
    /// Case body parts.
    pub(super) case_body_parts: Vec<GraphPartRef>,
    /// Whether bodies linearly reach the index switch.
    pub(super) index_bodies_linear: bool,
    /// Left case values.
    pub(super) case_values_left: Vec<ExprRef>,
    /// Right case values.
    pub(super) case_values_right: Vec<ExprRef>,
    /// Per-case pre-dispatch outputs.
    pub(super) outs: Vec<Vec<Stmt>>,
}

/// Read-only inputs of [`collect_case_bodies`].
pub(super) struct CollectCaseBodiesInputs<'a> {
    pub code: &'a std::rc::Rc<dyn GraphSource>,
    pub part: &'a GraphPartRef,
    pub branch_num: usize,
    pub case_body_parts: Vec<GraphPartRef>,
    pub index_switch_part: Option<&'a GraphPartRef>,
    pub index_bodies_linear: bool,
    pub case_values_left: Vec<ExprRef>,
    pub case_values_right: Vec<ExprRef>,
}

impl Avm2Graph {
    /// Java `check` collect loop.
    #[must_use]
    pub(super) fn collect_case_bodies(
        &self,
        graph: &mut GraphContext,
        cx: &mut PrintCx<'_>,
        stack: &mut TranslateStack,
        mut outs: Vec<Vec<Stmt>>,
        mut cnt: i32,
        inputs: &CollectCaseBodiesInputs<'_>,
    ) -> CollectState {
        let code = inputs.code;
        let part = inputs.part;
        let mut branch_num = inputs.branch_num;
        let mut case_body_parts = inputs.case_body_parts.clone();
        let index_switch_part = inputs.index_switch_part;
        let mut index_bodies_linear = inputs.index_bodies_linear;
        let mut case_values_left = inputs.case_values_left.clone();
        let mut case_values_right = inputs.case_values_right.clone();

        let mut part = part.clone();
        let mut branch_count: usize = 2;
        let mut ignored_parts: Vec<GraphPartRef> = Vec::new();
        for el in cx.output.loops.iter() {
            if let Some(cont) = el.borrow().loop_continue.clone() {
                ignored_parts.push(cont);
            }
        }

        'collect: loop {
            if contains_part(&ignored_parts, &part) {
                break;
            }
            let next_parts = part.borrow().next_parts.clone();
            if next_parts.len() == branch_count {
                let possible_next = next_parts[branch_num].clone();
                let reached = self.reached_from_case_statements(CaseReachedInputs {
                    graph: &mut *graph,
                    cx: &mut *cx,
                    code,
                    index_switch_part,
                    case_body_parts: &case_body_parts,
                    possible_next: &possible_next,
                    index_bodies_linear,
                });
                if reached {
                    break;
                }
            }

            // Special: In Flex (not air) there are these
            // blocks sometimes: if(false) { push; break; }
            if self.flex_special_case(code, &next_parts, branch_num, branch_count) {
                part = next_parts[branch_num].clone();
                branch_num = 0;
                branch_count = 1;
                continue 'collect;
            }
            let last_opcode = self.last_chain_opcode(&next_parts[branch_num]);
            let is_eq = next_parts.len() == branch_count
                && last_opcode == Some(avm2_instructions::IfStrictEq);
            let is_ne = next_parts.len() == branch_count
                && last_opcode == Some(avm2_instructions::IfStrictNe);
            if !is_eq && !is_ne {
                break;
            }
            let dispatch_part = next_parts[branch_num].clone();
            // Java catches GraphPartChangeException and
            // ignores it (falls out of the collect loop).
            let Some((out, sides)) = dispatch_strict_sides(graph, cx, stack, &dispatch_part, is_eq)
            else {
                break 'collect;
            };
            cnt += 1;
            part = dispatch_part;
            // Follow single-next/single-ref chain.
            follow_single_chain(&mut part);
            let part_next = part.borrow().next_parts.clone();
            let case_body = if is_eq {
                part_next[0].clone()
            } else {
                part_next[1].clone()
            };
            index_bodies_linear = index_bodies_linear
                && opt_graph_part_eq(
                    self.get_index_lookup_switch_target(&case_body).as_ref(),
                    index_switch_part,
                );
            case_body_parts.push(case_body);
            branch_num = usize::from(is_eq);
            outs.push(out);
            let (left, right) = sides;
            case_values_left.push(left);
            case_values_right.push(right);
            branch_count = 2;
        }

        CollectState {
            part,
            branch_num,
            cnt,
            case_body_parts,
            index_bodies_linear,
            case_values_left,
            case_values_right,
            outs,
        }
    }

    /// Whether the next part is already reached from a case body.
    fn reached_from_case_statements(&self, args: CaseReachedInputs) -> bool {
        let CaseReachedInputs {
            graph,
            cx,
            code,
            index_switch_part,
            case_body_parts,
            possible_next,
            index_bodies_linear,
        } = args;
        let linear_case = index_bodies_linear
            && possible_next.borrow().next_parts.len() == 2
            && matches!(
                self.last_chain_opcode(possible_next),
                Some(avm2_instructions::IfStrictEq | avm2_instructions::IfStrictNe)
            );
        if linear_case {
            let borrowed = cx.inputs.local_data.borrow();
            return leads_to(LeadsToInputs {
                local_data: &*borrowed,
                gr: graph,
                code: code.as_ref(),
                from: crate::helpers::expect_some(index_switch_part, "linear implies some"),
                part: possible_next,
                loops: cx.output.loops,
                throw_states: cx.inputs.throw_states,
                first_can_be_loop_continue: false,
            });
        }
        for case_body_part in case_body_parts {
            if part_eq(case_body_part, possible_next) {
                return true;
            }
            let borrowed = cx.inputs.local_data.borrow();
            if leads_to(LeadsToInputs {
                local_data: &*borrowed,
                gr: graph,
                code: code.as_ref(),
                from: case_body_part,
                part: possible_next,
                loops: cx.output.loops,
                throw_states: cx.inputs.throw_states,
                first_can_be_loop_continue: false,
            }) {
                return true;
            }
        }
        false
    }

    /// Flex `if(false) { push; break; }` block probe.
    fn flex_special_case(
        &self,
        code: &std::rc::Rc<dyn GraphSource>,
        next_parts: &[GraphPartRef],
        branch_num: usize,
        branch_count: usize,
    ) -> bool {
        let next_start = next_parts.get(branch_num).map(|next| next.borrow().start);
        next_parts.len() == branch_count
            && next_parts[branch_num].borrow().get_height() == 2
            && next_start.is_some_and(|start| {
                let code_len = code.size();
                let ip = if start >= code_len {
                    code_len - 1
                } else {
                    start
                };
                self.opcode_at(ip) == Some(avm2_instructions::Nop)
            })
            && self.last_chain_opcode(&next_parts[branch_num]) == Some(avm2_instructions::Jump)
    }
}

/// Arguments for `reached_from_case_body`.
struct CaseReachedInputs<'a, 'b> {
    graph: &'a mut GraphContext,
    cx: &'a mut PrintCx<'b>,
    code: &'a std::rc::Rc<dyn GraphSource>,
    index_switch_part: Option<&'a GraphPartRef>,
    case_body_parts: &'a [GraphPartRef],
    possible_next: &'a GraphPartRef,
    index_bodies_linear: bool,
}

/// Translates the dispatch part and extracts strict sides;
/// `None` falls out of the collect loop.
fn dispatch_strict_sides(
    graph: &mut GraphContext,
    cx: &mut PrintCx<'_>,
    stack: &mut TranslateStack,
    dispatch_part: &GraphPartRef,
    is_eq: bool,
) -> Option<(Vec<Stmt>, StrictSides)> {
    let Ok((top, translated_out)) = translate_part_get_stack_with_output_ir(
        graph,
        cx.inputs.local_data,
        dispatch_part,
        stack,
        cx.inputs.static_operation,
    ) else {
        return None;
    };
    let (is_strict_eq, sides): (bool, Option<StrictSides>) = match &top {
        Some(top_expr) => match &top_expr.kind {
            ExprKind::Binary {
                op: BinOp::StrictEq,
                ..
            } => (true, strict_sides(top_expr)),
            ExprKind::Binary {
                op: BinOp::StrictNeq,
                ..
            } => (false, strict_sides(top_expr)),
            _ => (false, None),
        },
        None => (false, None),
    };
    if (is_eq && !is_strict_eq) || (!is_eq && is_strict_eq) || sides.is_none() {
        return None;
    }
    sides.map(|sides| (translated_out, sides))
}

/// Follows a single-next/single-ref chain in place.
fn follow_single_chain(part: &mut GraphPartRef) {
    let mut guard: Vec<GraphPartRef> = Vec::new();
    loop {
        let next_parts_now = part.borrow().next_parts.clone();
        if next_parts_now.len() == 1
            && next_parts_now[0].borrow().refs.len() == 1
            && !contains_part(&guard, part)
        {
            guard.push(part.clone());
            *part = next_parts_now[0].clone();
        } else {
            break;
        }
    }
}
