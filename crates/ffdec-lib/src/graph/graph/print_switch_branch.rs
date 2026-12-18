// SPDX-License-Identifier: LGPL-3.0-or-later
//! Switch branch of `printGraph` (split of `Graph.java`):
//! unwinding ternar/if chains into case values, then calling
//! `handleSwitch` (see `handle_switch.rs`).
//!
//! `EqualsTypeItem`/`NotEqualsTypeItem` have no ported
//! implementors yet (AVM2 items land in the flash slice), so
//! the equality-chain unwinding currently always breaks —
//! same behavior as Java until those items exist.

use std::collections::HashMap;
use std::rc::Rc;

use crate::graph::graph::Graph;
use crate::graph::graph::cmd_list::{CmdList, cmd_last, cmd_push};
use crate::graph::graph::print_state::{PrintCx, PrintState};
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::binary_op_item::BinaryOpItemBase;
use crate::graph::model::comma_expression_item::CommaExpressionItem;
use crate::graph::model::default_item::DefaultItem;
use crate::graph::model::false_item::FalseItem;
use crate::graph::model::if_item::IfItem;
use crate::graph::model::integer_value_item::IntegerValueItem;
use crate::graph::model::pop_item::PopItem;
use crate::graph::model::push_item::PushItem;
use crate::graph::model::ternar_op_item::TernarOpItem;
use crate::graph::model::true_item::TrueItem;
use crate::graph::stop_part_kind::StopPartKind;
use crate::graph::translate_stack::TranslateStack;

fn int_value_of(item: &dyn GraphTargetItem) -> Option<i32> {
    item.as_any()
        .downcast_ref::<IntegerValueItem>()
        .map(super::super::model::integer_value_type_item::IntegerValueTypeItem::int_value)
}

fn is_equals_type(_item: &dyn GraphTargetItem) -> bool {
    // No EqualsTypeItem implementors ported yet (flash slice).
    false
}

fn is_not_equals_type(_item: &dyn GraphTargetItem) -> bool {
    false
}

fn binary_sides(
    item: &dyn GraphTargetItem,
) -> Option<(Box<dyn GraphTargetItem>, Box<dyn GraphTargetItem>)> {
    let base = item.as_any().downcast_ref::<BinaryOpItemBase>()?;
    Some((base.left_side.clone_box(), base.right_side.clone_box()))
}

impl Graph {
    /// Switch branch section (Java inline phase of
    /// `printGraph` for >2 next parts or a switch part).
    #[allow(
        clippy::too_many_arguments,
        clippy::cognitive_complexity,
        clippy::too_many_lines,
        clippy::expect_used,
        reason = "Java printGraph switch section kept whole"
    )]
    pub fn handle_switch_branch(
        &mut self,
        cx: &mut PrintCx<'_>,
        state: &mut PrintState,
        stack: &mut TranslateStack,
        _part: &GraphPartRef,
        next_parts: &[GraphPartRef],
        stop_part: &mut [GraphPartRef],
        stop_part_kind: &mut [StopPartKind],
        current_ret: &CmdList,
        ret_local: &mut CmdList,
        recursion_level: i32,
    ) {
        let line_start = cx.local_data.borrow().line_start_instruction();
        let Some(original_switched) = stack.pop() else {
            return;
        };
        self.make_all_commands_cmd(current_ret, stack);
        let mut switched = original_switched.clone_box();
        let mut switched_replaced = false;
        if switched.as_any().downcast_ref::<PopItem>().is_some()
            && cmd_last(current_ret)
                .is_some_and(|last| last.as_any().downcast_ref::<IfItem>().is_some())
        {
            switched = cmd_last(current_ret).expect("checked");
            switched_replaced = true;
        }

        let mut case_expressions: crate::graph::fast_hasher::FastHashMap<
            i32,
            Box<dyn GraphTargetItem>,
        > = crate::graph::fast_hasher::fast_hash_map();
        let mut case_expression_left_sides: crate::graph::fast_hasher::FastHashMap<
            i32,
            Box<dyn GraphTargetItem>,
        > = crate::graph::fast_hasher::fast_hash_map();
        let mut case_expression_right_sides: crate::graph::fast_hasher::FastHashMap<
            i32,
            Box<dyn GraphTargetItem>,
        > = crate::graph::fast_hasher::fast_hash_map();
        let mut case_comma_commands: HashMap<i32, Vec<Box<dyn GraphTargetItem>>> = HashMap::new();
        let mut comma_commands: Vec<Box<dyn GraphTargetItem>> = Vec::new();
        let mut default_branch: i32 = 0;
        let mut has_default_branch = false;
        let mut has_expr = false;

        let mut it = switched.clone_box();
        while it.as_any().downcast_ref::<TernarOpItem>().is_some()
            || it.as_any().downcast_ref::<IfItem>().is_some()
        {
            if let Some(ifi) = it.as_any().downcast_ref::<IfItem>().cloned() {
                let mut ii_on_true: Vec<Box<dyn GraphTargetItem>> =
                    ifi.on_true.iter().map(|i| i.clone_box()).collect();
                let mut ii_on_false: Vec<Box<dyn GraphTargetItem>> =
                    ifi.on_false.iter().map(|i| i.clone_box()).collect();
                if is_equals_type(ifi.expression.as_ref())
                    || is_not_equals_type(ifi.expression.as_ref())
                {
                    if is_not_equals_type(ifi.expression.as_ref()) {
                        std::mem::swap(&mut ii_on_true, &mut ii_on_false);
                    }
                    let last_is_int_push = ii_on_true.last().is_some_and(|last| {
                        last.as_any().downcast_ref::<PushItem>().is_some()
                            && last
                                .as_any()
                                .downcast_ref::<PushItem>()
                                .and_then(|push| push.value())
                                .is_some_and(|value| int_value_of(value).is_some())
                    });
                    if !ii_on_false.is_empty() && !ii_on_true.is_empty() && last_is_int_push {
                        let cpos = ii_on_true
                            .last()
                            .expect("checked")
                            .as_any()
                            .downcast_ref::<PushItem>()
                            .expect("checked")
                            .value()
                            .and_then(int_value_of)
                            .expect("checked");
                        case_comma_commands.insert(cpos, std::mem::take(&mut comma_commands));
                        if let Some((left, right)) = binary_sides(ifi.expression.as_ref()) {
                            case_expression_left_sides.insert(cpos, left);
                            case_expression_right_sides.insert(cpos, right);
                        }
                        comma_commands = ii_on_false[..ii_on_false.len() - 1]
                            .iter()
                            .map(|item| item.clone_box())
                            .collect();
                        let mut next_it = ii_on_false.last().expect("checked").clone_box();
                        if let Some(push) = next_it.as_any().downcast_ref::<PushItem>()
                            && let Some(value) = push.value()
                        {
                            next_it = value.clone_box();
                        }
                        it = next_it;
                    } else {
                        break;
                    }
                } else if ifi
                    .expression
                    .as_any()
                    .downcast_ref::<FalseItem>()
                    .is_some()
                    && !ii_on_false.is_empty()
                {
                    it = ii_on_false.last().expect("checked").clone_box();
                } else if ifi.expression.as_any().downcast_ref::<TrueItem>().is_some()
                    && !ii_on_true.is_empty()
                {
                    it = ii_on_true.last().expect("checked").clone_box();
                } else {
                    break;
                }
            } else if let Some(to) = it.as_any().downcast_ref::<TernarOpItem>().cloned() {
                let mut to_on_true = to.on_true.clone_box();
                let mut to_on_false = to.on_false.clone_box();
                if is_equals_type(to.expression.as_ref())
                    || is_not_equals_type(to.expression.as_ref())
                {
                    if is_not_equals_type(to.expression.as_ref()) {
                        std::mem::swap(&mut to_on_true, &mut to_on_false);
                    }
                    if let Some(cpos) = int_value_of(to_on_true.as_ref()) {
                        if let Some((left, right)) = binary_sides(to.expression.as_ref()) {
                            case_expression_left_sides.insert(cpos, left);
                            case_expression_right_sides.insert(cpos, right);
                        }
                        case_comma_commands.insert(cpos, std::mem::take(&mut comma_commands));
                        comma_commands = Vec::new();
                        it = to_on_false.clone_box();
                        if let Some(ce) = it.as_any().downcast_ref::<CommaExpressionItem>() {
                            comma_commands = ce.commands[..ce.commands.len() - 1]
                                .iter()
                                .map(|item| item.clone_box())
                                .collect();
                            it = ce.commands.last().expect("checked").clone_box();
                        }
                    } else {
                        break;
                    }
                } else if to.expression.as_any().downcast_ref::<FalseItem>().is_some() {
                    it = to_on_false;
                } else if to.expression.as_any().downcast_ref::<TrueItem>().is_some() {
                    it = to_on_true;
                } else {
                    break;
                }
            } else {
                break;
            }
        }

        if switched_replaced && !case_expression_right_sides.is_empty() {
            current_ret
                .borrow_mut()
                .remove_at(current_ret.borrow().len().saturating_sub(1));
        } else {
            switched = original_switched.clone_box();
        }

        if let Some(default_value) = int_value_of(it.as_ref())
            && int_value_of(switched.as_ref()).is_none()
        {
            default_branch = default_value;
            has_default_branch = true;
        }

        let mut case_expression_other_sides: crate::graph::fast_hasher::FastHashMap<
            i32,
            Box<dyn GraphTargetItem>,
        > = crate::graph::fast_hasher::fast_hash_map();
        if !case_expression_right_sides.is_empty() {
            let first_item = case_expression_right_sides
                .values()
                .next()
                .expect("checked non-empty")
                .clone_box();
            let same_right = case_expression_right_sides
                .values()
                .all(|item| item.item_equals(first_item.as_ref()));
            if same_right {
                case_expressions = std::mem::take(&mut case_expression_left_sides);
                case_expression_other_sides = std::mem::take(&mut case_expression_right_sides);
                switched = first_item;
                has_expr = true;
            } else {
                let first_left = case_expression_left_sides
                    .values()
                    .next()
                    .expect("checked non-empty")
                    .clone_box();
                let same_left = case_expression_left_sides
                    .values()
                    .all(|item| item.item_equals(first_left.as_ref()));
                if same_left {
                    case_expressions = std::mem::take(&mut case_expression_right_sides);
                    case_expression_other_sides = std::mem::take(&mut case_expression_left_sides);
                    switched = first_left;
                    has_expr = true;
                }
            }
        }

        let default_index = if has_expr {
            usize::try_from(1 + default_branch).unwrap_or(0)
        } else {
            0
        };
        let default_part = next_parts
            .get(default_index)
            .cloned()
            .unwrap_or_else(|| next_parts[0].clone());
        let mut case_values: Vec<Box<dyn GraphTargetItem>> = Vec::new();
        let mut case_body_parts: Vec<GraphPartRef> = Vec::new();
        let mut additional_default_values: Vec<Box<dyn GraphTargetItem>> = Vec::new();
        let mut additional_default_position: i32 = -1;
        let mut pos: i32 = 0;
        for (_i, next_part) in next_parts.iter().enumerate().skip(1) {
            if !has_expr {
                if Rc::ptr_eq(next_part, &default_part) {
                    additional_default_position =
                        i32::try_from(case_values.len()).unwrap_or(i32::MAX);
                    additional_default_values.push(Box::new(IntegerValueItem::new(
                        self.dialect.clone(),
                        None,
                        line_start.clone(),
                        pos,
                    )));
                    pos += 1;
                    continue;
                }
                case_values.push(Box::new(IntegerValueItem::new(
                    self.dialect.clone(),
                    None,
                    line_start.clone(),
                    pos,
                )));
            } else if let Some(expr) = case_expressions.get(&pos) {
                let mut expr_box = expr.clone_box();
                if let Some(commands) = case_comma_commands.get(&pos)
                    && !commands.is_empty()
                {
                    let mut expr_commands: Vec<Box<dyn GraphTargetItem>> =
                        commands.iter().map(|item| item.clone_box()).collect();
                    expr_commands.push(expr_box.clone_box());
                    expr_box = Box::new(CommaExpressionItem::new(
                        self.dialect.clone(),
                        None,
                        expr_box.base().line_start_item.clone(),
                        expr_commands,
                    ));
                }
                case_values.push(expr_box);
            } else if has_default_branch && pos == default_branch {
                case_values.push(Box::new(DefaultItem::new(self.dialect.clone())));
            } else {
                pos += 1;
                continue;
            }
            case_body_parts.push(next_part.clone());
            pos += 1;
        }

        self.make_all_commands_cmd(current_ret, stack);
        let (mut switch_item, next, ti) = self.handle_switch(
            cx,
            switched,
            original_switched.base().src.clone(),
            stack,
            stop_part,
            stop_part_kind,
            &case_values,
            &default_part,
            &case_body_parts,
            recursion_level,
        );
        switch_item.additional_default_position = additional_default_position;
        switch_item.additional_default_values = additional_default_values;
        let other_sides: Vec<Box<dyn GraphTargetItem>> =
            case_expression_other_sides.into_values().collect();
        self.check_switch(
            &*cx.local_data.borrow(),
            &mut switch_item,
            &other_sides,
            current_ret,
        );
        cmd_push(
            current_ret,
            Box::new(switch_item) as Box<dyn GraphTargetItem>,
        );
        if let Some(next_part) = next {
            if let Some(ti_item) = ti {
                cmd_push(ret_local, ti_item);
            } else {
                state.next_one_part = Some(next_part);
            }
        }
    }

    /// Checks a switch (Java `checkSwitch` hook; base no-op).
    pub fn base_check_switch(
        &self,
        _local_data: &dyn crate::flash::base_local_data::BaseLocalData,
        _switch_item: &mut crate::graph::model::switch_item::SwitchItem,
        _other_sides: &[Box<dyn GraphTargetItem>],
        _output: &CmdList,
    ) {
    }
}
