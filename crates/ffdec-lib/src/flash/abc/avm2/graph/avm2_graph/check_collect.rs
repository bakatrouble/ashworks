// SPDX-License-Identifier: LGPL-3.0-or-later
//! Case-body collection split of the `check` hook:
//! walks chained strict-equality dispatches from
//! `AVM2Graph.check` (Java collect loop).

use crate::flash::abc::avm2::instructions::avm2_instructions;
use crate::flash::abc::avm2::model::operations::strict_eq_avm2_item::StrictEqAvm2Item;
use crate::flash::abc::avm2::model::operations::strict_neq_avm2_item::StrictNeqAvm2Item;
use crate::graph::graph::Graph;
use crate::graph::graph::print_state::PrintCx;
use crate::graph::graph_part::{GraphPartRef, contains_part, part_eq};
use crate::graph::graph_source::GraphSource;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::translate_stack::TranslateStack;

use super::Avm2Graph;
use super::check_hook_helpers::{
    StrictSides, opt_part_eq, strict_sides_from_eq, strict_sides_from_ne,
};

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
    pub(super) case_values_left: Vec<Box<dyn GraphTargetItem>>,
    /// Right case values.
    pub(super) case_values_right: Vec<Box<dyn GraphTargetItem>>,
    /// Per-case pre-dispatch outputs.
    pub(super) outs: Vec<Vec<Box<dyn GraphTargetItem>>>,
}

impl Avm2Graph {
    /// Java `check` collect loop.
    #[allow(
        clippy::too_many_arguments,
        clippy::too_many_lines,
        clippy::cognitive_complexity,
        clippy::expect_used,
        reason = "Java inline collect loop over the shared check locals; expects guard the checked dispatch shapes"
    )]
    pub(super) fn collect_case_bodies(
        &self,
        graph: &mut Graph,
        cx: &mut PrintCx<'_>,
        code: &std::rc::Rc<dyn GraphSource>,
        stack: &mut TranslateStack,
        part: &GraphPartRef,
        branch_num: usize,
        case_body_parts: Vec<GraphPartRef>,
        index_switch_part: Option<&GraphPartRef>,
        index_bodies_linear: bool,
        case_values_left: Vec<Box<dyn GraphTargetItem>>,
        case_values_right: Vec<Box<dyn GraphTargetItem>>,
        outs: Vec<Vec<Box<dyn GraphTargetItem>>>,
        cnt: i32,
    ) -> CollectState {
        let mut part = part.clone();
        let mut branch_num = branch_num;
        let mut case_body_parts = case_body_parts;
        let mut index_bodies_linear = index_bodies_linear;
        let mut case_values_left = case_values_left;
        let mut case_values_right = case_values_right;
        let mut outs = outs;
        let mut cnt = cnt;
        let mut branch_count: usize = 2;
        let mut ignored_parts: Vec<GraphPartRef> = Vec::new();
        for el in cx.loops.iter() {
            if let Some(cont) = el.borrow().loop_continue.clone() {
                ignored_parts.push(cont);
            }
        }

        'collect: loop {
            let mut out: Vec<Box<dyn GraphTargetItem>> = Vec::new();
            if contains_part(&ignored_parts, &part) {
                break;
            }
            let next_parts = part.borrow().next_parts.clone();
            if next_parts.len() == branch_count {
                let possible_next = next_parts[branch_num].clone();
                let mut reached_from_case_body = false;
                let linear_case = index_bodies_linear
                    && possible_next.borrow().next_parts.len() == 2
                    && matches!(
                        self.last_chain_opcode(&possible_next),
                        Some(avm2_instructions::IfStrictEq | avm2_instructions::IfStrictNe)
                    );
                if linear_case {
                    let borrowed = cx.local_data.borrow();
                    reached_from_case_body = crate::graph::graph_part::reachability::leads_to(
                        &*borrowed,
                        graph,
                        code.as_ref(),
                        index_switch_part.expect("linear implies some"),
                        &possible_next,
                        cx.loops,
                        cx.throw_states,
                        false,
                    );
                } else {
                    for case_body_part in &case_body_parts {
                        if part_eq(case_body_part, &possible_next) {
                            reached_from_case_body = true;
                            break;
                        }
                        let borrowed = cx.local_data.borrow();
                        if crate::graph::graph_part::reachability::leads_to(
                            &*borrowed,
                            graph,
                            code.as_ref(),
                            case_body_part,
                            &possible_next,
                            cx.loops,
                            cx.throw_states,
                            false,
                        ) {
                            reached_from_case_body = true;
                            break;
                        }
                    }
                }
                if reached_from_case_body {
                    break;
                }
            }

            // Special: In Flex (not air) there are these
            // blocks sometimes: if(false) { push; break; }
            let next_start = next_parts.get(branch_num).map(|next| next.borrow().start);
            let flex_special = next_parts.len() == branch_count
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
                && self.last_chain_opcode(&next_parts[branch_num]) == Some(avm2_instructions::Jump);
            if flex_special {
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
            let Ok(top) = graph.translate_part_get_stack_with_output(
                cx.local_data,
                &dispatch_part,
                stack,
                cx.static_operation,
                &mut out,
            ) else {
                break 'collect;
            };
            let (is_strict_eq, sides): (bool, Option<StrictSides>) = if let Some(top_item) = &top
                && let Some(eq) = top_item.as_any().downcast_ref::<StrictEqAvm2Item>()
            {
                (true, Some(strict_sides_from_eq(eq)))
            } else if let Some(top_item) = &top
                && let Some(ne) = top_item.as_any().downcast_ref::<StrictNeqAvm2Item>()
            {
                (false, Some(strict_sides_from_ne(ne)))
            } else {
                (false, None)
            };
            if (is_eq && !is_strict_eq) || (is_ne && is_strict_eq) || sides.is_none() {
                break 'collect;
            }
            cnt += 1;
            part = dispatch_part;
            // Follow single-next/single-ref chain.
            {
                let mut guard: Vec<GraphPartRef> = Vec::new();
                loop {
                    let next_parts_now = part.borrow().next_parts.clone();
                    if next_parts_now.len() == 1
                        && next_parts_now[0].borrow().refs.len() == 1
                        && !contains_part(&guard, &part)
                    {
                        guard.push(part.clone());
                        part = next_parts_now[0].clone();
                    } else {
                        break;
                    }
                }
            }
            let part_next = part.borrow().next_parts.clone();
            let case_body = if is_eq {
                part_next[0].clone()
            } else {
                part_next[1].clone()
            };
            index_bodies_linear = index_bodies_linear
                && opt_part_eq(
                    self.get_index_lookup_switch_target(&case_body).as_ref(),
                    index_switch_part,
                );
            case_body_parts.push(case_body);
            branch_num = usize::from(is_eq);
            outs.push(out);
            let (left, right) = sides.expect("sides checked above");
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
}
