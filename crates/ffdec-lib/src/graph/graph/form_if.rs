// SPDX-License-Identifier: LGPL-3.0-or-later
//! `IfItem` formation from branch lists (split of
//! `Graph.java` printGraph if section): short-circuit
//! preparation and condition-on-empty handling.

use crate::graph::graph::Graph;
use crate::graph::graph::cmd_list::{
    CmdList, cmd_extend_plain, cmd_is_empty, cmd_len, cmd_push, cmd_snapshot, cmd_take_items,
};
use crate::graph::graph::print_state::{PrintCx, PrintState};
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::and_item::AndItem;
use crate::graph::model::duplicate_item::DuplicateItem;
use crate::graph::model::false_item::FalseItem;
use crate::graph::model::has_temp_index::temp_index_of;
use crate::graph::model::if_item::IfItem;
use crate::graph::model::not_item::NotItem;
use crate::graph::model::or_item::OrItem;
use crate::graph::model::pop_item::PopItem;
use crate::graph::model::true_item::TrueItem;
use crate::graph::translate_stack::TranslateStack;

impl Graph {
    /// If/short-circuit formation (Java else-branch of the
    /// two-way section in `printGraph`).
    #[allow(
        clippy::too_many_arguments,
        clippy::cognitive_complexity,
        clippy::too_many_lines,
        reason = "Java if/short-circuit formation kept sequential"
    )]
    pub(crate) fn form_if_or_short_circuit(
        &mut self,
        cx: &mut PrintCx<'_>,
        _state: &mut PrintState,
        stack: &mut TranslateStack,
        part: &GraphPartRef,
        current_ret: &CmdList,
        expr: &mut Box<dyn GraphTargetItem>,
        on_true: &mut CmdList,
        on_false: &mut CmdList,
        nps: &[GraphPartRef],
    ) {
        let line_start = cx.local_data.borrow().line_start_instruction();
        let mut is_if = true;
        if cmd_is_empty(on_true) && !cmd_is_empty(on_false) {
            *expr = expr.invert(None);
            std::mem::swap(on_true, on_false);
        }
        let last_index = i32::try_from(cmd_len(on_true)).unwrap_or(i32::MAX) - 1;
        // Borrowed reads (FLEX-247): snapshot-cloning the
        // branch list deep-cloned its whole subtree per if.
        let (short_circuit_right_side, first_is_pop) = {
            let borrowed = on_true.borrow();
            (
                self.get_short_circuit_right_side(borrowed.items()),
                borrowed
                    .items()
                    .first()
                    .is_some_and(|item| item.as_any().downcast_ref::<PopItem>().is_some()),
            )
        };
        let mut short_circuit_condition = expr.clone_box();
        if short_circuit_right_side.is_some() {
            // Java passes the live currentRet list; the base
            // hook is identity (documented deviation).
            let mut snapshot = cmd_snapshot(current_ret);
            short_circuit_condition =
                self.prepare_short_circuit_condition(short_circuit_condition, &mut snapshot, stack);
        }
        if !stack.is_empty()
            && last_index >= 0
            && first_is_pop
            && (last_index == 0 || short_circuit_right_side.is_some())
        {
            if last_index > 0 {
                if let Some(right_side) = short_circuit_right_side
                    && let Some(original_prev) = stack.pop()
                {
                    let prev_box = original_prev.clone_box();
                    let left_side = short_circuit_condition.get_not_coerced_no_dup();
                    let inverted_left_side =
                        if let Some(not_item) = left_side.as_any().downcast_ref::<NotItem>() {
                            not_item.get_original().map_or_else(
                                || left_side.invert(None),
                                super::super::graph_target_item::GraphTargetItem::clone_box,
                            )
                        } else {
                            left_side.invert(None)
                        };
                    let can_match_repeated = temp_index_of(prev_box.as_ref()).is_none()
                        && temp_index_of(left_side.as_ref()).is_none()
                        && prev_box.base().output_pos >= 0
                        && prev_box.base().output_pos == left_side.base().output_pos
                        && !prev_box.has_side_effect()
                        && !left_side.has_side_effect();
                    let prev_through_dup = prev_box.get_through_duplicate();
                    let hide_empty_true_false = true;
                    let identical = |a: &dyn GraphTargetItem, b: &dyn GraphTargetItem| {
                        a.as_any().type_id() == b.as_any().type_id() && a.value_equals(b)
                    };
                    // Take the cell's items out (Java mutates
                    // the live list) instead of snapshot-clone
                    // + clone-write-back (FLEX-252); restored
                    // below on paths that do not consume them.
                    let mut cur_vec = Some(cmd_take_items(current_ret));
                    let matches_left = left_side.as_any().downcast_ref::<DuplicateItem>().is_some()
                        || identical(
                            left_side.get_not_coerced().as_ref(),
                            prev_through_dup.as_ref(),
                        )
                        || (can_match_repeated
                            && left_side
                                .get_not_coerced()
                                .value_equals(prev_through_dup.as_ref()));
                    let matches_inverted = inverted_left_side
                        .as_any()
                        .downcast_ref::<DuplicateItem>()
                        .is_some()
                        || identical(
                            inverted_left_side.get_not_coerced().as_ref(),
                            prev_through_dup.as_ref(),
                        )
                        || (can_match_repeated
                            && inverted_left_side
                                .get_not_coerced()
                                .value_equals(prev_through_dup.as_ref()));
                    if matches_left {
                        let mut empty: Vec<Box<dyn GraphTargetItem>> = Vec::new();
                        let cur_items = cur_vec.as_mut().unwrap_or(&mut empty);
                        let prev_expr = self.get_short_circuit_left_side(
                            original_prev.clone_box(),
                            left_side.as_ref(),
                            cur_items,
                            stack,
                        );
                        cmd_extend_plain(current_ret, cur_vec.take().unwrap_or_default());
                        is_if = false;
                        if hide_empty_true_false
                            && crate::graph::graph_target_item::target_base::not_coerced_no_dup_ref(
                                prev_expr.as_ref(),
                            )
                            .as_any()
                            .downcast_ref::<FalseItem>()
                            .is_some()
                        {
                            stack.push(right_side);
                        } else if hide_empty_true_false
                            && crate::graph::graph_target_item::target_base::not_coerced_no_dup_ref(
                                right_side.as_ref(),
                            )
                            .as_any()
                            .downcast_ref::<FalseItem>()
                            .is_some()
                        {
                            stack.push(prev_expr);
                        } else {
                            stack.push(Box::new(OrItem::new(
                                self.dialect.clone(),
                                None,
                                line_start.clone(),
                                prev_expr,
                                right_side,
                            )));
                        }
                    } else if matches_inverted {
                        let inverted_no_dup =
                            crate::graph::graph_target_item::target_base::not_coerced_no_dup_ref(
                                inverted_left_side.as_ref(),
                            );
                        let mut empty: Vec<Box<dyn GraphTargetItem>> = Vec::new();
                        let cur_items = cur_vec.as_mut().unwrap_or(&mut empty);
                        let prev_expr = self.get_short_circuit_left_side(
                            original_prev.clone_box(),
                            inverted_no_dup,
                            cur_items,
                            stack,
                        );
                        cmd_extend_plain(current_ret, cur_vec.take().unwrap_or_default());
                        is_if = false;
                        if hide_empty_true_false
                            && crate::graph::graph_target_item::target_base::not_coerced_no_dup_ref(
                                prev_expr.as_ref(),
                            )
                            .as_any()
                            .downcast_ref::<TrueItem>()
                            .is_some()
                        {
                            stack.push(right_side);
                        } else if hide_empty_true_false
                            && crate::graph::graph_target_item::target_base::not_coerced_no_dup_ref(
                                right_side.as_ref(),
                            )
                            .as_any()
                            .downcast_ref::<TrueItem>()
                            .is_some()
                        {
                            stack.push(prev_expr);
                        } else {
                            stack.push(Box::new(AndItem::new(
                                self.dialect.clone(),
                                None,
                                line_start.clone(),
                                prev_expr,
                                right_side,
                            )));
                        }
                    } else if prev_through_dup
                        .as_any()
                        .downcast_ref::<FalseItem>()
                        .is_some()
                    {
                        is_if = false;
                        let inverted_left = left_side.invert(None);
                        if hide_empty_true_false
                            && crate::graph::graph_target_item::target_base::not_coerced_no_dup_ref(
                                inverted_left.as_ref(),
                            )
                            .as_any()
                            .downcast_ref::<TrueItem>()
                            .is_some()
                        {
                            stack.push(right_side);
                        } else if hide_empty_true_false
                            && crate::graph::graph_target_item::target_base::not_coerced_no_dup_ref(
                                right_side.as_ref(),
                            )
                            .as_any()
                            .downcast_ref::<TrueItem>()
                            .is_some()
                        {
                            stack.push(inverted_left);
                        } else {
                            stack.push(Box::new(AndItem::new(
                                self.dialect.clone(),
                                None,
                                line_start.clone(),
                                inverted_left,
                                right_side,
                            )));
                        }
                    } else if prev_through_dup
                        .as_any()
                        .downcast_ref::<TrueItem>()
                        .is_some()
                    {
                        is_if = false;
                        if hide_empty_true_false
                            && crate::graph::graph_target_item::target_base::not_coerced_no_dup_ref(
                                left_side.as_ref(),
                            )
                            .as_any()
                            .downcast_ref::<FalseItem>()
                            .is_some()
                        {
                            stack.push(right_side);
                        } else if hide_empty_true_false
                            && crate::graph::graph_target_item::target_base::not_coerced_no_dup_ref(
                                right_side.as_ref(),
                            )
                            .as_any()
                            .downcast_ref::<FalseItem>()
                            .is_some()
                        {
                            stack.push(left_side);
                        } else {
                            stack.push(Box::new(OrItem::new(
                                self.dialect.clone(),
                                None,
                                line_start.clone(),
                                left_side,
                                right_side,
                            )));
                        }
                    } else {
                        stack.push(original_prev);
                    }
                    if let Some(rest) = cur_vec.take() {
                        cmd_extend_plain(current_ret, rest);
                    }
                }
            } else {
                is_if = false;
            }
        }

        if is_if {
            self.make_all_commands_cmd(current_ret, stack);
            let mut if_item_box: Box<dyn GraphTargetItem> = Box::new(IfItem::new(
                self.dialect.clone(),
                None,
                line_start.clone(),
                expr.invert(None),
                cmd_take_items(on_true),
                cmd_take_items(on_false),
            ));
            if let Some(if_ref) = if_item_box.as_any_mut().downcast_mut::<IfItem>() {
                if_ref.decision_part = Some(part.clone());
                if_ref.on_true_part = Some(nps[0].clone());
                if_ref.on_false_part = Some(nps[1].clone());
            }
            // `process_sub_blk` with no replacement only
            // reads (FLEX-247): check first, then move the
            // item instead of deep-cloning it into the list.
            let sub_blk = Self::process_sub_blk(&mut if_item_box, None);
            cmd_push(current_ret, if_item_box);
            if sub_blk {
                stack.push(Box::new(PopItem::new(
                    self.dialect.clone(),
                    None,
                    line_start,
                )));
            }
        }
    }
}
