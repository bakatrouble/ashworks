// SPDX-License-Identifier: LGPL-3.0-or-later
//! Switch-merge segment of `AVM2Graph.finalProcess`:
//! folds a popped-object switch into the preceding
//! switch when case bodies are push-int/break stubs.
//! Java object identity ports as cloned snapshots
//! (documented deviation; mutations before a bail-out
//! `continue loopi` persist, as upstream).

use crate::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
use crate::graph::graph::Graph;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::break_item::BreakItem;
use crate::graph::model::default_item::DefaultItem;
use crate::graph::model::false_item::FalseItem;
use crate::graph::model::if_item::IfItem;
use crate::graph::model::integer_value_item::IntegerValueItem;
use crate::graph::model::integer_value_type_item::IntegerValueTypeItem;
use crate::graph::model::loop_item::LoopItem;
use crate::graph::model::pop_item::PopItem;
use crate::graph::model::push_item::PushItem;
use crate::graph::model::switch_item::SwitchItem;

use super::Avm2Graph;

/// Integer value of an `IntegerValueTypeItem` (Java
/// `((IntegerValueTypeItem) item).intValue()`).
fn int_value_of(item: &dyn GraphTargetItem) -> Option<i32> {
    if let Some(int_item) = item.as_any().downcast_ref::<IntegerValueAvm2Item>() {
        Some(int_item.value)
    } else {
        item.as_any()
            .downcast_ref::<IntegerValueItem>()
            .map(IntegerValueTypeItem::int_value)
    }
}

impl Avm2Graph {
    /// Java `finalProcess` switch-merge segment
    /// (`loopi:` loop over adjacent switch items).
    #[allow(
        clippy::too_many_lines,
        clippy::cognitive_complexity,
        clippy::expect_used,
        reason = "faithful port of the Java switch-merge segment; expect guards the just-checked switch downcasts"
    )]
    pub(super) fn final_process_merge_switches(
        &self,
        graph: &mut Graph,
        list: &mut Vec<Box<dyn GraphTargetItem>>,
    ) {
        let mut i = 1usize;
        'outer: while i < list.len() {
            let (prev_snapshot, this_snapshot) = {
                let Some(prev) = list[i - 1].as_any().downcast_ref::<SwitchItem>() else {
                    i += 1;
                    continue;
                };
                let Some(this) = list[i].as_any().downcast_ref::<SwitchItem>() else {
                    i += 1;
                    continue;
                };
                if this
                    .switched_object
                    .as_any()
                    .downcast_ref::<PopItem>()
                    .is_none()
                {
                    i += 1;
                    continue;
                }
                (prev.clone(), this.clone())
            };
            // Expressions map from prev stub bodies.
            let mut expressions_map: Vec<(i32, Box<dyn GraphTargetItem>)> = Vec::new();
            let mut default_int: i32 = -1;
            for (k, case_value) in this_snapshot.case_values.iter().enumerate() {
                let _ = k;
                if case_value.as_any().downcast_ref::<DefaultItem>().is_some() {
                    continue;
                }
                if int_value_of(case_value.as_ref()).is_none() {
                    i += 1;
                    continue 'outer;
                }
            }
            for j in 0..prev_snapshot.case_commands.len() {
                let Some(value_index) = prev_snapshot
                    .values_mapping
                    .iter()
                    .position(|mapped| *mapped == i32::try_from(j).unwrap_or(-1))
                else {
                    i += 1;
                    continue 'outer;
                };
                let current_expression = &prev_snapshot.case_values[value_index];
                let commands = &prev_snapshot.case_commands[j];
                if commands.len() > 2 {
                    i += 1;
                    continue 'outer;
                }
                let mut delta = 0usize;
                if current_expression
                    .as_any()
                    .downcast_ref::<DefaultItem>()
                    .is_some()
                    && prev_snapshot.case_commands.len() >= 2
                    && let Some(if_item) = commands
                        .first()
                        .and_then(|item| item.as_any().downcast_ref::<IfItem>())
                    && if_item
                        .expression
                        .as_any()
                        .downcast_ref::<FalseItem>()
                        .is_some()
                {
                    delta += 1;
                }
                let is_last = j + 1 == prev_snapshot.case_commands.len();
                if !(is_last && commands.len() == delta + 1) {
                    if commands.len() != 2 + delta {
                        i += 1;
                        continue 'outer;
                    }
                    let Some(br) = commands[delta + 1].as_any().downcast_ref::<BreakItem>() else {
                        i += 1;
                        continue 'outer;
                    };
                    if br.loop_id != prev_snapshot.loop_ref().borrow().id {
                        i += 1;
                        continue 'outer;
                    }
                }
                let Some(push_item) = commands
                    .get(delta)
                    .and_then(|item| item.as_any().downcast_ref::<PushItem>())
                else {
                    i += 1;
                    continue 'outer;
                };
                let Some(pushed_value) = push_item.value() else {
                    i += 1;
                    continue 'outer;
                };
                let Some(pushed_int) = int_value_of(pushed_value) else {
                    i += 1;
                    continue 'outer;
                };
                let is_default = current_expression
                    .as_any()
                    .downcast_ref::<DefaultItem>()
                    .is_some();
                expressions_map.push((pushed_int, current_expression.clone_box()));
                if is_default {
                    default_int = pushed_int;
                }
            }
            let _ = default_int;

            // Additional-default relocation on this switch.
            let mut default_index: i32 = -1;
            for (k, case_value) in this_snapshot.case_values.iter().enumerate() {
                if case_value.as_any().downcast_ref::<DefaultItem>().is_some() {
                    default_index = i32::try_from(k).unwrap_or(-1);
                    continue;
                }
                if int_value_of(case_value.as_ref()).is_none() {
                    i += 1;
                    continue 'outer;
                }
            }
            if default_index > -1
                && !this_snapshot.additional_default_values.is_empty()
                && this_snapshot.additional_default_position > -1
            {
                let default_pos = usize::try_from(default_index).expect("default index");
                let mut default_body_index = this_snapshot.values_mapping[default_pos];
                if this_snapshot.additional_default_position != default_index {
                    let previous_body_index = this_snapshot.values_mapping[usize::try_from(
                        this_snapshot.additional_default_position,
                    )
                    .expect("additional default position")];
                    let this_switch = list[i]
                        .as_any_mut()
                        .downcast_mut::<SwitchItem>()
                        .expect("this switch");
                    let old_index =
                        usize::try_from(default_body_index).expect("default body index");
                    let default_body = this_switch.case_commands.remove(old_index);
                    let new_default_body_index = if previous_body_index > default_body_index {
                        previous_body_index - 1
                    } else {
                        previous_body_index
                    };
                    this_switch.case_commands.insert(
                        usize::try_from(new_default_body_index).expect("new body index"),
                        default_body,
                    );
                    for mapped in &mut this_switch.values_mapping {
                        let mut body_index = *mapped;
                        if body_index == default_body_index {
                            body_index = new_default_body_index;
                        } else {
                            if body_index > default_body_index {
                                body_index -= 1;
                            }
                            if body_index >= new_default_body_index {
                                body_index += 1;
                            }
                        }
                        *mapped = body_index;
                    }
                    let new_index =
                        usize::try_from(new_default_body_index).expect("new body index");
                    let last_is_breakable = this_switch
                        .case_commands
                        .get(new_index)
                        .and_then(|commands| commands.last())
                        .is_some_and(|last_cmd| {
                            !crate::graph::model::exit_item::is_exit_item(last_cmd.as_ref())
                                && last_cmd.as_any().downcast_ref::<BreakItem>().is_none()
                                && last_cmd
                                    .as_any()
                                    .downcast_ref::<crate::graph::model::continue_item::ContinueItem>()
                                    .is_none()
                        });
                    if last_is_breakable {
                        let loop_id = this_switch.loop_ref().borrow().id;
                        let dialect = this_switch.base().dialect.clone();
                        this_switch.case_commands[new_index]
                            .push(Box::new(BreakItem::new(dialect, None, None, loop_id)));
                    }
                    default_body_index = new_default_body_index;
                }
                let this_switch = list[i]
                    .as_any_mut()
                    .downcast_mut::<SwitchItem>()
                    .expect("this switch");
                this_switch.case_values.remove(default_pos);
                this_switch.values_mapping.remove(default_pos);
                let add_pos = usize::try_from(this_snapshot.additional_default_position)
                    .expect("additional default position");
                let dialect = this_switch.base().dialect.clone();
                this_switch
                    .case_values
                    .insert(add_pos, Box::new(DefaultItem::new(dialect)));
                this_switch
                    .values_mapping
                    .insert(add_pos, default_body_index);
                for value in this_snapshot.additional_default_values.iter().rev() {
                    this_switch.case_values.insert(add_pos, value.clone_box());
                    this_switch
                        .values_mapping
                        .insert(add_pos, default_body_index);
                }
            }

            // This switch's int expressions.
            let mut this_expressions: Vec<i32> = Vec::new();
            {
                let this_now = list[i]
                    .as_any()
                    .downcast_ref::<SwitchItem>()
                    .expect("this switch");
                for case_value in &this_now.case_values {
                    if case_value.as_any().downcast_ref::<DefaultItem>().is_some() {
                        continue;
                    }
                    let Some(cv) = int_value_of(case_value.as_ref()) else {
                        i += 1;
                        continue 'outer;
                    };
                    this_expressions.push(cv);
                }
            }
            let mut no_case_expressions: Vec<i32> = expressions_map
                .iter()
                .map(|(key, _)| *key)
                .filter(|key| !this_expressions.contains(key))
                .collect();
            no_case_expressions.sort_unstable();

            // Rewrite this switch cases against the map.
            {
                let mut k = 0usize;
                while k < list[i]
                    .as_any()
                    .downcast_ref::<SwitchItem>()
                    .expect("this switch")
                    .case_values
                    .len()
                {
                    let (is_default, cv) = {
                        let this_now = list[i]
                            .as_any()
                            .downcast_ref::<SwitchItem>()
                            .expect("this switch");
                        let case_value = &this_now.case_values[k];
                        let is_default =
                            case_value.as_any().downcast_ref::<DefaultItem>().is_some();
                        let cv = if is_default {
                            None
                        } else {
                            int_value_of(case_value.as_ref())
                        };
                        (is_default, cv)
                    };
                    if is_default {
                        let this_switch = list[i]
                            .as_any_mut()
                            .downcast_mut::<SwitchItem>()
                            .expect("this switch");
                        let m = this_switch.values_mapping[k];
                        this_switch.case_values.remove(k);
                        this_switch.values_mapping.remove(k);
                        for e in &no_case_expressions {
                            let expr = expressions_map
                                .iter()
                                .find(|(key, _)| key == e)
                                .map(|(_, value)| value.clone_box())
                                .expect("expression mapped");
                            this_switch.case_values.insert(k, expr);
                            this_switch.values_mapping.insert(k, m);
                            k += 1;
                        }
                        k = k.saturating_sub(1);
                        let found_elsewhere = this_switch.values_mapping.contains(&m);
                        if !found_elsewhere {
                            this_switch
                                .case_commands
                                .remove(usize::try_from(m).expect("case body index"));
                            for mapped in &mut this_switch.values_mapping {
                                if *mapped > m {
                                    *mapped -= 1;
                                }
                            }
                        }
                    } else {
                        let cv = cv.expect("int case value");
                        let mapped_expr = expressions_map
                            .iter()
                            .find(|(key, _)| *key == cv)
                            .map(|(_, value)| value.clone_box());
                        let this_switch = list[i]
                            .as_any_mut()
                            .downcast_mut::<SwitchItem>()
                            .expect("this switch");
                        if let Some(expr) = mapped_expr {
                            this_switch.case_values[k] = expr;
                        } else {
                            this_switch.remove_value(k);
                            k = k.saturating_sub(1);
                        }
                    }
                    k += 1;
                }
            }

            list[i]
                .as_any_mut()
                .downcast_mut::<SwitchItem>()
                .expect("this switch")
                .switched_object = prev_snapshot.switched_object.clone_box();
            list.remove(i - 1);
            i -= 1;
            let this_switch = list[i]
                .as_any_mut()
                .downcast_mut::<SwitchItem>()
                .expect("this switch");
            graph.fix_switch_end(this_switch);
            i += 1;
        }
        let _ = self;
    }
}
