// SPDX-License-Identifier: LGPL-3.0-or-later
//! `check` hook split of `AVM2Graph`: detects
//! chained strict-equality dispatch sequences and
//! forms a `SwitchItem` (Java lines 1997-2274).
//! `getLastPartSourceItem` opcode tests read the
//! instruction at the chain end directly from the
//! AVM2 code (the trait-object source item cannot
//! downcast to its definition; documented
//! equivalent for this source).

use crate::flash::abc::avm2::instructions::avm2_instructions;
use crate::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
use crate::flash::abc::avm2::model::operations::strict_eq_avm2_item::StrictEqAvm2Item;
use crate::flash::abc::avm2::model::operations::strict_neq_avm2_item::StrictNeqAvm2Item;
use crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
use crate::graph::graph::Graph;
use crate::graph::graph::cmd_list::{CmdList, cmd_extend_plain, cmd_list_from, cmd_take_items};
use crate::graph::graph::print_state::PrintCx;
use crate::graph::graph_part::{GraphPartRef, contains_part, part_eq};
use crate::graph::graph_source::GraphSource;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::comma_expression_item::CommaExpressionItem;
use crate::graph::stop_part_kind::StopPartKind;
use crate::graph::translate_stack::TranslateStack;

use super::Avm2Graph;
use super::check_hook_helpers::{clone_items, opt_part_eq, register_sides, strict_sides};

impl Avm2Graph {
    /// Opcode of the last instruction of a part
    /// chain (Java `getLastPartSourceItem` +
    /// definition test).
    pub(super) fn last_chain_opcode(&self, part: &GraphPartRef) -> Option<i32> {
        let mut current = part.clone();
        let mut visited: Vec<GraphPartRef> = Vec::new();
        loop {
            if contains_part(&visited, &current) {
                return None;
            }
            visited.push(current.clone());
            let (end, next_parts) = {
                let borrowed = current.borrow();
                (borrowed.end, borrowed.next_parts.clone())
            };
            if next_parts.len() == 1 && next_parts[0].borrow().refs.len() == 1 {
                current = next_parts[0].clone();
                continue;
            }
            let code = self.code.borrow();
            return code
                .code
                .get(usize::try_from(end).unwrap_or(0))
                .map(|ins| ins.definition.code);
        }
    }

    pub(super) fn opcode_at(&self, ip: i32) -> Option<i32> {
        let code = self.code.borrow();
        code.code
            .get(usize::try_from(ip).unwrap_or(0))
            .map(|ins| ins.definition.code)
    }

    /// Java `check`.
    #[allow(
        clippy::too_many_arguments,
        clippy::too_many_lines,
        clippy::cognitive_complexity,
        clippy::expect_used,
        reason = "faithful port of the Java AVM2Graph.check switch-detection body; expect guards the linear-index shape checked above"
    )]
    pub(super) fn check_impl(
        &self,
        graph: &mut Graph,
        cx: &mut PrintCx<'_>,
        current_ret: &CmdList,
        code: &std::rc::Rc<dyn GraphSource>,
        stack: &mut TranslateStack,
        _parent: Option<&GraphPartRef>,
        part: &GraphPartRef,
        stop_part: &[GraphPartRef],
        stop_part_kind: &[StopPartKind],
        output: &CmdList,
        _current_loop: Option<&crate::graph::loop_::LoopRef>,
    ) -> Option<Vec<Box<dyn GraphTargetItem>>> {
        let next_len = part.borrow().next_parts.len();
        if next_len != 2 || stack.is_empty() {
            return None;
        }
        let peek_is_strict = {
            let peeked = stack.peek()?;
            peeked.as_any().downcast_ref::<StrictEqAvm2Item>().is_some()
                || peeked
                    .as_any()
                    .downcast_ref::<StrictNeqAvm2Item>()
                    .is_some()
        };
        if !peek_is_strict {
            return None;
        }
        let switch_start_item = code.get(part.borrow().start);
        let mut switched_object: Option<Box<dyn GraphTargetItem>> = {
            let borrowed = output.borrow();
            borrowed
                .items()
                .last()
                .and_then(|item| item.as_any().downcast_ref::<SetLocalAvm2Item>())
                .and_then(|set_local| set_local.get_value())
                .map(crate::graph::graph_target_item::GraphTargetItem::clone_box)
        };

        let first_set = stack.pop()?;
        let (first_left, first_right) = strict_sides(first_set.as_ref())?;
        let mut case_values_left: Vec<Box<dyn GraphTargetItem>> = vec![first_left];
        let mut case_values_right: Vec<Box<dyn GraphTargetItem>> = vec![first_right];
        let mut outs: Vec<Vec<Box<dyn GraphTargetItem>>> = vec![Vec::new()];

        let orig_part = part.clone();
        let mut part = part.clone();
        let mut case_body_parts: Vec<GraphPartRef> = Vec::new();
        let end_opcode = self.opcode_at(part.borrow().end);
        let mut branch_num: usize;
        if end_opcode == Some(avm2_instructions::IfStrictNe) {
            branch_num = 0;
            case_body_parts.push(part.borrow().next_parts[1].clone());
        } else {
            branch_num = 1;
            case_body_parts.push(part.borrow().next_parts[0].clone());
        }
        let mut cnt: i32 = 1;
        let index_switch_part = self.get_index_lookup_switch_target(&case_body_parts[0]);
        let mut index_bodies_linear = index_switch_part.is_some();

        let collected = self.collect_case_bodies(
            graph,
            cx,
            code,
            stack,
            &part,
            branch_num,
            std::mem::take(&mut case_body_parts),
            index_switch_part.as_ref(),
            index_bodies_linear,
            std::mem::take(&mut case_values_left),
            std::mem::take(&mut case_values_right),
            std::mem::take(&mut outs),
            cnt,
        );
        part = collected.part;
        branch_num = collected.branch_num;
        cnt = collected.cnt;
        case_body_parts = collected.case_body_parts;
        index_bodies_linear = collected.index_bodies_linear;
        case_values_left = collected.case_values_left;
        case_values_right = collected.case_values_right;
        outs = collected.outs;

        // Non-integer switches first use strict comparisons
        // to select an index and then dispatch through a
        // shared lookupswitch.
        let lookup_switch_part = self.get_linear_lookup_switch_target(&case_body_parts[0]);
        let simple_index_selection = cx.loops.is_empty()
            && cx.throw_states.is_empty()
            && index_bodies_linear
            && part
                .borrow()
                .next_parts
                .get(branch_num)
                .is_some_and(|next| {
                    opt_part_eq(
                        self.get_index_lookup_switch_target(next).as_ref(),
                        index_switch_part.as_ref(),
                    )
                });
        if let Some(lookup_part) = &lookup_switch_part
            && !simple_index_selection
        {
            let mut all_linear = true;
            for case_body_part in &case_body_parts {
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
                stack.push(first_set);
                return None;
            }
        }

        // It's not switch, it's an if.
        if case_body_parts.len() == 2 {
            let mut is_if = false;
            for reference in part.borrow().refs.clone() {
                if !part_eq(&reference, &orig_part) {
                    let borrowed = cx.local_data.borrow();
                    if !crate::graph::graph_part::reachability::leads_to(
                        &*borrowed,
                        graph,
                        code.as_ref(),
                        &orig_part,
                        &reference,
                        cx.loops,
                        cx.throw_states,
                        false,
                    ) {
                        is_if = true;
                        break;
                    }
                }
            }
            if !is_if {
                for reference in case_body_parts[1].borrow().refs.clone() {
                    if !part_eq(&reference, &orig_part) {
                        let borrowed = cx.local_data.borrow();
                        if !crate::graph::graph_part::reachability::leads_to(
                            &*borrowed,
                            graph,
                            code.as_ref(),
                            &orig_part,
                            &reference,
                            cx.loops,
                            cx.throw_states,
                            false,
                        ) {
                            is_if = true;
                            break;
                        }
                    }
                }
            }
            if is_if {
                stack.push(first_set);
                return None;
            }
        }
        if case_body_parts.len() < 2 {
            stack.push(first_set);
            return None;
        }

        // Determine whether local register is always on the
        // left or on the right side of === operator.
        let (left_reg, right_reg) = register_sides(&case_values_left, &case_values_right);
        let mut case_values_map: Vec<Box<dyn GraphTargetItem>> = clone_items(&case_values_left);
        let mut other_side: Vec<Box<dyn GraphTargetItem>> = Vec::new();
        if left_reg >= 0 {
            switched_object = Some(Box::new(LocalRegAvm2Item::new(
                None,
                None,
                left_reg,
                None,
                Some(crate::graph::type_item::TypeItem::unbounded_boxed()),
            )));
            case_values_map = clone_items(&case_values_right);
            other_side = clone_items(&case_values_left);
        } else if right_reg >= 0 {
            switched_object = Some(Box::new(LocalRegAvm2Item::new(
                None,
                None,
                right_reg,
                None,
                Some(crate::graph::type_item::TypeItem::unbounded_boxed()),
            )));
            other_side = clone_items(&case_values_right);
        }

        for i in 0..case_values_map.len() {
            if !outs[i].is_empty() {
                outs[i].push(case_values_map[i].clone_box());
                let commands = std::mem::take(&mut outs[i]);
                case_values_map[i] = Box::new(CommaExpressionItem::new(
                    graph.dialect.clone(),
                    None,
                    None,
                    commands,
                ));
            }
        }

        if (left_reg < 0 && right_reg < 0) || cnt == 1 {
            stack.push(first_set);
            return None;
        }

        let next_part = part.borrow().next_parts[branch_num].clone();
        part = next_part;
        let mut default_part = part.clone();
        let default_is_jump = {
            let start = default_part.borrow().start;
            start < code.size() && self.opcode_at(start) == Some(avm2_instructions::Jump)
        };
        if default_is_jump
            && default_part.borrow().refs.len() == 1
            && !graph.part_is_loop_cont_bre_pre(&default_part, cx.loops, cx.throw_states)
        {
            let next_part = default_part.borrow().next_parts.first().cloned();
            if let Some(next) = next_part {
                default_part = next;
            }
        }

        // makeAllCommands(output, stack)
        {
            let mut items = cmd_take_items(output);
            graph.make_all_commands(&mut items, stack);
            cmd_extend_plain(output, items);
        }
        let (mut switch_item, next_ref, ti_ref) = graph.handle_switch(
            cx,
            switched_object
                .unwrap_or_else(|| Box::new(crate::graph::model::any_item::AnyItem::new())),
            Some(switch_start_item),
            stack,
            stop_part,
            stop_part_kind,
            &case_values_map,
            &default_part,
            &case_body_parts,
            0,
        );
        let mut ret_items: Vec<Box<dyn GraphTargetItem>> = {
            let borrowed = output.borrow();
            borrowed
                .items()
                .iter()
                .map(|item| item.clone_box())
                .collect()
        };
        if ret_items.is_empty() {
            graph.check_switch(
                &*cx.local_data.borrow(),
                &mut switch_item,
                &other_side,
                current_ret,
            );
        } else {
            let ret_cell = cmd_list_from(clone_items(&ret_items));
            graph.check_switch(
                &*cx.local_data.borrow(),
                &mut switch_item,
                &other_side,
                &ret_cell,
            );
            ret_items = cmd_take_items(&ret_cell);
        }
        ret_items.push(Box::new(switch_item));
        if let Some(next_part) = next_ref {
            if let Some(ti_item) = ti_ref {
                ret_items.push(ti_item);
            } else {
                let ret_cell = graph.print_graph_inner(
                    cx,
                    stack,
                    None,
                    Some(next_part),
                    Some(stop_part.to_vec()),
                    Some(stop_part_kind.to_vec()),
                    None,
                    0,
                );
                ret_items.extend(cmd_take_items(&ret_cell));
            }
        }
        Some(ret_items)
    }
}
