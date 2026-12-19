// SPDX-License-Identifier: LGPL-3.0-or-later
//! If processing of `Graph` (split of `Graph.java`):
//! `processIfs`, `checkContinueAtTheEnd`, `isEmpty` (list),
//! and `processSubBlk`.
//!
//! The if item is taken out of the list while processing;
//! Java list indices after it shift by one (box-out index
//! translation is documented at each site). Java's
//! `checkContinueAtTheEnd` removal loop removes while
//! iterating (skipping elements) — replicated literally.

use crate::graph::block::{block_subs_mut, is_block_item};
use crate::graph::graph::Graph;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::loop_::LoopRef;
use crate::graph::mark_item::MarkItem;
use crate::graph::model::break_item::BreakItem;
use crate::graph::model::continue_item::ContinueItem;
use crate::graph::model::exit_item::is_exit_item;
use crate::graph::model::if_item::IfItem;
use crate::graph::model::loop_item::as_loop_item;
use crate::graph::model::push_item::PushItem;
use crate::graph::model::script_end_item::ScriptEndItem;

fn continue_loop_id(item: &dyn GraphTargetItem) -> Option<i64> {
    item.as_any()
        .downcast_ref::<ContinueItem>()
        .map(|cont| cont.loop_id)
}
fn break_loop_id(item: &dyn GraphTargetItem) -> Option<i64> {
    item.as_any()
        .downcast_ref::<BreakItem>()
        .map(|br| br.loop_id)
}
fn is_break_or_exit(item: &dyn GraphTargetItem) -> bool {
    item.as_any().downcast_ref::<BreakItem>().is_some() || is_exit_item(item)
}
fn is_exit_or_continue_or_break(item: &dyn GraphTargetItem) -> bool {
    is_break_or_exit(item) || item.as_any().downcast_ref::<ContinueItem>().is_some()
}

impl Graph {
    /// Processes ifs (Java final `processIfs`): hoists shared
    /// continues/breaks out of branches and normalizes branch
    /// control flow.
    pub fn process_ifs(&mut self, list: &mut Vec<Box<dyn GraphTargetItem>>) {
        if self.do_not_process_ifs {
            return;
        }
        let mut i = 0;
        while i < list.len() {
            if is_block_item(list[i].as_ref()) {
                let loop_ref = as_loop_item(list[i].as_ref()).map(|li| li.loop_ref().clone());
                if let Some(subs) = block_subs_mut(&mut list[i]) {
                    for sub in subs {
                        self.process_ifs(sub);
                        if let Some(loop_ref) = &loop_ref {
                            self.check_continue_at_the_end(sub, loop_ref);
                        }
                    }
                }
            }
            if list[i].as_any().downcast_ref::<IfItem>().is_some() {
                let mut boxed = list.remove(i);
                let Some(ifi) = boxed.as_any_mut().downcast_mut::<IfItem>() else {
                    list.insert(i, boxed);
                    i += 1;
                    continue;
                };
                Self::process_one_if(ifi, list, i);
                list.insert(i, boxed);
            }
            i += 1;
        }
    }

    /// One if item (Java inline phases of `processIfs`); `list`
    /// currently lacks the if box (logically at index `i`), so
    /// Java index `i+1` maps to Rust index `i`, `i+2` to `i+1`.
    #[expect(
        clippy::too_many_lines,
        reason = "Java processIfs per-if phases kept sequential"
    )]
    fn process_one_if(ifi: &mut IfItem, list: &mut Vec<Box<dyn GraphTargetItem>>, i: usize) {
        // Both branches end with continue of the same loop:
        // hoist onFalse's continue after the if.
        if !ifi.on_true.is_empty()
            && !ifi.on_false.is_empty()
            && continue_loop_id(ifi.on_true[ifi.on_true.len() - 1].as_ref())
                == continue_loop_id(ifi.on_false[ifi.on_false.len() - 1].as_ref())
            && continue_loop_id(ifi.on_true[ifi.on_true.len() - 1].as_ref()).is_some()
        {
            let moved = ifi.on_false.remove(ifi.on_false.len() - 1);
            list.insert(i, moved);
        }

        // Next item is continue and onTrue ends with the same
        // continue (onFalse empty): drop the in-branch one.
        if i < list.len()
            && let Some(next_id) = list[i]
                .as_any()
                .downcast_ref::<ContinueItem>()
                .map(|c| c.loop_id)
            && ifi.on_false.is_empty()
            && !ifi.on_true.is_empty()
            && continue_loop_id(ifi.on_true[ifi.on_true.len() - 1].as_ref()) == Some(next_id)
        {
            ifi.on_true.pop();
        }

        // onFalse ends exit/break and onTrue ends continue:
        // hoist the continue after the if.
        if !ifi.on_true.is_empty()
            && !ifi.on_false.is_empty()
            && is_break_or_exit(ifi.on_false[ifi.on_false.len() - 1].as_ref())
            && ifi.on_true[ifi.on_true.len() - 1]
                .as_any()
                .downcast_ref::<ContinueItem>()
                .is_some()
        {
            let moved = ifi.on_true.remove(ifi.on_true.len() - 1);
            list.insert(i, moved);
        }

        // onTrue ends exit/continue/break: move onFalse after.
        if !ifi.on_true.is_empty()
            && !ifi.on_false.is_empty()
            && is_exit_or_continue_or_break(ifi.on_true[ifi.on_true.len() - 1].as_ref())
        {
            let on_false_items = std::mem::take(&mut ifi.on_false);
            for (offset, item) in on_false_items.into_iter().enumerate() {
                list.insert(i + offset, item);
            }
        }

        // Prefer continue/return/throw/break in onTrue.
        if !ifi.on_false.is_empty()
            && is_exit_or_continue_or_break(ifi.on_false[ifi.on_false.len() - 1].as_ref())
            && ifi.on_false[ifi.on_false.len() - 1]
                .as_any()
                .downcast_ref::<ScriptEndItem>()
                .is_none()
            && (ifi.on_true.is_empty()
                || !is_exit_or_continue_or_break(ifi.on_true[ifi.on_true.len() - 1].as_ref()))
        {
            ifi.expression = ifi.expression.invert(None);
            let old_on_true = std::mem::take(&mut ifi.on_true);
            ifi.on_true = std::mem::take(&mut ifi.on_false);
            // ifi.on_false now empty (taken above).
            for (offset, item) in old_on_true.into_iter().enumerate() {
                list.insert(i + offset, item);
            }
        }

        // Next item is break, onFalse empty, onTrue ends continue.
        // Java guards `!onTrue.isEmpty()` before indexing its
        // last item (Graph.java:3550-3551); an earlier phase may
        // have popped onTrue's only continue.
        if i < list.len()
            && list[i].as_any().downcast_ref::<BreakItem>().is_some()
            && ifi.on_false.is_empty()
            && !ifi.on_true.is_empty()
            && continue_loop_id(ifi.on_true[ifi.on_true.len() - 1].as_ref()).is_some()
        {
            ifi.expression = ifi.expression.invert(None);
            let old_on_true = std::mem::take(&mut ifi.on_true);
            for (offset, item) in old_on_true.into_iter().enumerate() {
                list.insert(i + 1 + offset, item);
            }
            let break_item = list.remove(i);
            ifi.on_true.push(break_item);
        }

        // Last item exit/break, onFalse empty, onTrue ends
        // continue: swap branches and move following items in.
        if i < list.len()
            && list
                .last()
                .is_some_and(|last| is_break_or_exit(last.as_ref()))
            && ifi.on_false.is_empty()
            && !ifi.on_true.is_empty()
            && ifi.on_true[ifi.on_true.len() - 1]
                .as_any()
                .downcast_ref::<ContinueItem>()
                .is_some()
        {
            ifi.expression = ifi.expression.invert(None);
            let mut on_true_items: Vec<Box<dyn GraphTargetItem>> = list.drain(i..).collect();
            let old_on_true = std::mem::take(&mut ifi.on_true);
            for (offset, item) in old_on_true.into_iter().enumerate() {
                list.insert(i + offset, item);
            }
            ifi.on_true.append(&mut on_true_items);
        }

        // Duplicated continue/break right after the if.
        if i < list.len() && ifi.on_false.is_empty() && !ifi.on_true.is_empty() {
            if continue_loop_id(ifi.on_true[ifi.on_true.len() - 1].as_ref()).is_some()
                && continue_loop_id(ifi.on_true[ifi.on_true.len() - 1].as_ref())
                    == list[i]
                        .as_any()
                        .downcast_ref::<ContinueItem>()
                        .map(|c| c.loop_id)
            {
                ifi.on_true.pop();
            }
            // Java re-reads onTrue's last here (would throw if the
            // pop emptied it); guarded in Rust.
            if !ifi.on_true.is_empty()
                && break_loop_id(ifi.on_true[ifi.on_true.len() - 1].as_ref()).is_some()
                && break_loop_id(ifi.on_true[ifi.on_true.len() - 1].as_ref())
                    == list[i]
                        .as_any()
                        .downcast_ref::<BreakItem>()
                        .map(|b| b.loop_id)
            {
                ifi.on_true.pop();
            }
        }
    }

    /// Checks continue at the end of a block and removes it
    /// when from the nearest loop (Java `checkContinueAtTheEnd`).
    pub fn check_continue_at_the_end(
        &self,
        commands: &mut Vec<Box<dyn GraphTargetItem>>,
        loop_ref: &LoopRef,
    ) {
        if commands.is_empty() {
            return;
        }
        let loop_id = loop_ref.borrow().id;
        let mut index = i32::try_from(commands.len()).unwrap_or(i32::MAX) - 1;
        while index >= 0 {
            let item = &commands[usize::try_from(index).unwrap_or(0)];
            if item.as_any().downcast_ref::<ContinueItem>().is_some()
                || item.as_any().downcast_ref::<BreakItem>().is_some()
            {
                index -= 1;
                continue;
            }
            break;
        }
        if index < i32::try_from(commands.len()).unwrap_or(i32::MAX) - 1 {
            let mut k = usize::try_from((index + 2).max(0)).unwrap_or(0);
            while k < commands.len() {
                commands.remove(k);
                k += 1;
            }
        }
        if !commands.is_empty()
            && continue_loop_id(commands[commands.len() - 1].as_ref()) == Some(loop_id)
        {
            commands.pop();
        }
    }

    /// Whether a command list is empty (Java final `isEmpty`):
    /// empty, or a single `MarkItem`.
    #[must_use]
    pub fn is_empty_list(list: &[Box<dyn GraphTargetItem>]) -> bool {
        if list.is_empty() {
            return true;
        }
        list.len() == 1 && list[0].as_any().downcast_ref::<MarkItem>().is_some()
    }

    /// Processes a block's subs for push replacement (Java
    /// `processSubBlk`): when every sub ends in a push (or a
    /// nested block that does), the replacement's value is
    /// installed; returns whether all subs qualified and at
    /// least one push was seen.
    pub fn process_sub_blk(
        block_item: &mut Box<dyn GraphTargetItem>,
        replacement: Option<&dyn GraphTargetItem>,
    ) -> bool {
        let Some(subs) = block_subs_mut(block_item) else {
            return false;
        };
        let mut all_sub_push = true;
        let mut at_least_one = false;
        for sub in subs {
            if sub.is_empty() {
                continue;
            }
            let mut last_pos = sub.len() - 1;
            let mut has_break = false;
            if sub[last_pos].as_any().downcast_ref::<BreakItem>().is_some() && sub.len() >= 2 {
                has_break = true;
                last_pos -= 1;
            }
            if is_block_item(sub[last_pos].as_ref()) {
                if Self::process_sub_blk(&mut sub[last_pos], replacement) {
                    at_least_one = true;
                } else {
                    all_sub_push = false;
                }
            } else if let Some(push) = sub[last_pos].as_any().downcast_ref::<PushItem>() {
                if let Some(replacement_item) = replacement {
                    let push_value = push
                        .value()
                        .map(crate::graph::graph_target_item::GraphTargetItem::clone_box);
                    let mut replacement_clone = replacement_item.clone_box();
                    replacement_clone.base_mut().value = push_value.map(std::rc::Rc::from);
                    sub[last_pos] = replacement_clone;
                    if has_break {
                        sub.pop();
                    }
                }
                at_least_one = true;
            } else if !is_exit_item(sub[last_pos].as_ref()) {
                all_sub_push = false;
            }
        }
        all_sub_push && at_least_one
    }
}
