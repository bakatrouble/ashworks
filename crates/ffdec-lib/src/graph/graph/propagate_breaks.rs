// SPDX-License-Identifier: LGPL-3.0-or-later
//! Break propagation of `Graph` (split of `Graph.java`):
//! `propagateBreaks`, `changeContinueToBreak`,
//! `changeBreakToBreak`.
//!
//! Java worklists hold live sublist references; here the
//! "last command path" walks are recursive descents over the
//! owned tree (transformations are per-list, so depth-first
//! order is equivalent), and loop bodies are taken out /
//! put back where Java keeps live lists.

use crate::graph::block::{block_subs_mut, is_block_item};
use crate::graph::graph::Graph;
use crate::graph::graph::change_breaks::{loop_body_mut, rename_breaks_tree};
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::break_item::BreakItem;
use crate::graph::model::continue_item::ContinueItem;
use crate::graph::model::exit_item::is_exit_item;
use crate::graph::model::if_item::IfItem;
use crate::graph::model::loop_item::{LoopItem, as_loop_item};
use crate::graph::model::switch_item::SwitchItem;
use crate::graph::model::universal_loop_item::UniversalLoopItem;
use crate::graph::model::while_item::WhileItem;

impl Graph {
    /// Propagates breaks through switches and loops (Java
    /// `propagateBreaks`).
    #[allow(
        clippy::too_many_lines,
        reason = "Java propagateBreaks kept sequential"
    )]
    pub fn propagate_breaks(&mut self, list: &mut Vec<Box<dyn GraphTargetItem>>) {
        let mut i = 0;
        while i < list.len() {
            if is_block_item(list[i].as_ref())
                && let Some(subs) = block_subs_mut(&mut list[i])
            {
                for sub in subs {
                    self.propagate_breaks(sub);
                }
            }
            if list[i].as_any().downcast_ref::<SwitchItem>().is_some() {
                self.propagate_switch_breaks(list, i);
            }
            self.propagate_loop_breaks(list, i);
            i += 1;
        }
    }

    /// Switch part of `propagateBreaks` for the switch at
    /// `list[index]`.
    #[allow(
        clippy::expect_used,
        reason = "Java dereferences the checked switch item"
    )]
    fn propagate_switch_breaks(&mut self, list: &mut [Box<dyn GraphTargetItem>], index: usize) {
        let sw_loop_id = list[index]
            .as_any()
            .downcast_ref::<SwitchItem>()
            .map_or(-1, |sw| sw.loop_ref().borrow().id);
        let case_count = list[index]
            .as_any()
            .downcast_ref::<SwitchItem>()
            .map_or(0, |sw| sw.case_commands.len());
        if case_count == 0 {
            return;
        }
        let last_empty = list[index]
            .as_any()
            .downcast_ref::<SwitchItem>()
            .is_some_and(|sw| sw.case_commands[case_count - 1].is_empty());
        if last_empty {
            return;
        }

        for h in 0..case_count {
            let has_break = {
                let Some(sw) = list[index].as_any().downcast_ref::<SwitchItem>() else {
                    return;
                };
                let com = &sw.case_commands[h];
                if com.is_empty() {
                    continue;
                }
                let has_break = com.last().is_some_and(|last| {
                    last.as_any()
                        .downcast_ref::<BreakItem>()
                        .is_some_and(|br| br.loop_id == sw_loop_id)
                });
                if h + 1 != case_count && !has_break {
                    continue;
                }
                has_break
            };
            // Java copies the case list minus a trailing
            // break (shallow: items shared). The port pops
            // the trailing break from the live list instead,
            // processes the last-command path, then restores.
            let mut com = {
                let sw = list[index]
                    .as_any_mut()
                    .downcast_mut::<SwitchItem>()
                    .expect("checked");
                std::mem::take(&mut sw.case_commands[h])
            };
            let popped_break = if has_break { com.pop() } else { None };
            self.propagate_last_path(&mut com, sw_loop_id);
            if let Some(br) = popped_break {
                com.push(br);
            }
            let sw = list[index]
                .as_any_mut()
                .downcast_mut::<SwitchItem>()
                .expect("checked");
            sw.case_commands[h] = com;
        }

        // Remove breaks of the switch in last commands of the
        // last case.
        {
            let sw = list[index]
                .as_any_mut()
                .downcast_mut::<SwitchItem>()
                .expect("checked");
            let last_idx = sw.case_commands.len() - 1;
            Self::remove_switch_breaks_last(&mut sw.case_commands[last_idx], sw_loop_id);
        }
        // Inner switch in last case: retarget outer breaks.
        let inner_switch_loop_id = {
            let Some(sw) = list[index].as_any().downcast_ref::<SwitchItem>() else {
                return;
            };
            let last_case = &sw.case_commands[case_count - 1];
            if last_case.is_empty() {
                return;
            }
            match last_case[last_case.len() - 1]
                .as_any()
                .downcast_ref::<SwitchItem>()
            {
                Some(inner) => Some(inner.loop_ref().borrow().id),
                None => return,
            }
        };
        if let Some(inner_id) = inner_switch_loop_id {
            let sw = list[index]
                .as_any_mut()
                .downcast_mut::<SwitchItem>()
                .expect("checked");
            let last_idx = sw.case_commands.len() - 1;
            let last_case = &mut sw.case_commands[last_idx];
            let inner = last_case.last_mut().expect("checked");
            rename_breaks_tree(inner, sw_loop_id, inner_id);
        }
    }

    /// Java todos walk over the last-command path of `list`
    /// (Loop A of the switch section): loop items are
    /// transformed, blocks descend into subs (only the last
    /// sub for switches).
    fn propagate_last_path(&mut self, list: &mut Vec<Box<dyn GraphTargetItem>>, sw_loop_id: i64) {
        let Some(last_index) = list.len().checked_sub(1) else {
            return;
        };
        if as_loop_item(list[last_index].as_ref()).is_some() {
            self.propagate_inner_loop_last(list, last_index, sw_loop_id);
            return;
        }
        if is_block_item(list[last_index].as_ref()) {
            let last_is_switch = list[last_index]
                .as_any()
                .downcast_ref::<SwitchItem>()
                .is_some();
            if let Some(subs) = block_subs_mut(&mut list[last_index]) {
                let sub_count = subs.len();
                for (sub_idx, sub) in subs.into_iter().enumerate() {
                    if last_is_switch && sub_idx + 1 != sub_count {
                        continue;
                    }
                    self.propagate_last_path(sub, sw_loop_id);
                }
            }
        }
    }

    /// Loop-item transform of the last-command path (Loop A).
    #[allow(
        clippy::needless_range_loop,
        clippy::expect_used,
        reason = "case index walk mirrors Java"
    )]
    fn propagate_inner_loop_last(
        &mut self,
        list: &mut [Box<dyn GraphTargetItem>],
        last_index: usize,
        sw_loop_id: i64,
    ) {
        if let Some(inner_switch) = list[last_index].as_any_mut().downcast_mut::<SwitchItem>() {
            let inner_loop_id = inner_switch.loop_ref().borrow().id;
            let case_count = inner_switch.case_commands.len();
            for k in 0..case_count {
                let case = &mut inner_switch.case_commands[k];
                if case.is_empty() {
                    continue;
                }
                let last_case_item = &case[case.len() - 1];
                let is_control = last_case_item
                    .as_any()
                    .downcast_ref::<BreakItem>()
                    .is_some()
                    || last_case_item
                        .as_any()
                        .downcast_ref::<ContinueItem>()
                        .is_some()
                    || is_exit_item(last_case_item.as_ref());
                if is_control || k + 1 == case_count {
                    Self::change_break_to_break(case, sw_loop_id, inner_loop_id);
                }
            }
            self.fix_switch_end(inner_switch);
            return;
        }
        // Non-switch loop: retarget breaks in its body.
        let inner_loop_id =
            as_loop_item(list[last_index].as_ref()).map_or(-1, |li| li.loop_ref().borrow().id);
        if let Some(body) = loop_body_mut(&mut list[last_index]) {
            Self::change_break_to_break(body, sw_loop_id, inner_loop_id);
        }
        if list[last_index]
            .as_any()
            .downcast_ref::<UniversalLoopItem>()
            .is_some()
        {
            let converted = {
                let universal = list[last_index]
                    .as_any_mut()
                    .downcast_mut::<UniversalLoopItem>()
                    .expect("checked");
                let mut body = universal.take_commands();
                let detected = body.first().and_then(|first| {
                    let ifi = first.as_any().downcast_ref::<IfItem>()?;
                    if !ifi.on_false.is_empty() || ifi.on_true.len() != 1 {
                        return None;
                    }
                    let br = ifi.on_true[0].as_any().downcast_ref::<BreakItem>()?;
                    (br.loop_id == inner_loop_id).then(|| ifi.clone())
                });
                if let Some(ifi) = detected {
                    body.remove(0);
                    let expr = vec![ifi.expression.clone_box().invert(None)];
                    Some(WhileItem::new(
                        self.dialect.clone(),
                        universal.get_src(),
                        universal.get_line_start_item(),
                        universal.loop_ref().clone(),
                        Some(expr),
                        Some(body),
                    ))
                } else {
                    universal.set_commands(body);
                    None
                }
            };
            if let Some(wh) = converted {
                list[last_index] = Box::new(wh);
            }
        }
    }

    /// Loop B: removes trailing switch breaks along the last
    /// command path.
    fn remove_switch_breaks_last(list: &mut Vec<Box<dyn GraphTargetItem>>, sw_loop_id: i64) {
        let Some(last_index) = list.len().checked_sub(1) else {
            return;
        };
        if list[last_index]
            .as_any()
            .downcast_ref::<BreakItem>()
            .is_some_and(|br| br.loop_id == sw_loop_id)
        {
            list.pop();
            return;
        }
        if as_loop_item(list[last_index].as_ref()).is_some() {
            return;
        }
        if is_block_item(list[last_index].as_ref())
            && let Some(subs) = block_subs_mut(&mut list[last_index])
        {
            for sub in subs {
                Self::remove_switch_breaks_last(sub, sw_loop_id);
            }
        }
    }
}
