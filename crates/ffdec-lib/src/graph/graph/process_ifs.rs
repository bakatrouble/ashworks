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
use crate::graph::item_arena::{ItemId, current_arena, ids_from_boxes, ids_to_boxes};
use crate::graph::loop_::LoopRef;
use crate::graph::mark_item::MarkItem;
use crate::graph::model::break_item::BreakItem;
use crate::graph::model::continue_item::ContinueItem;
use crate::graph::model::exit_item::is_exit_item;
use crate::graph::model::if_item::IfItem;
use crate::graph::model::loop_item::as_loop_item;
use crate::graph::model::push_item::PushItem;

pub(super) fn continue_loop_id(item: &dyn GraphTargetItem) -> Option<i64> {
    item.as_any()
        .downcast_ref::<ContinueItem>()
        .map(|cont| cont.loop_id)
}
pub(super) fn break_loop_id(item: &dyn GraphTargetItem) -> Option<i64> {
    item.as_any()
        .downcast_ref::<BreakItem>()
        .map(|br| br.loop_id)
}
pub(super) fn is_break_or_exit(item: &dyn GraphTargetItem) -> bool {
    item.as_any().downcast_ref::<BreakItem>().is_some() || is_exit_item(item)
}
pub(super) fn is_exit_or_continue_or_break(item: &dyn GraphTargetItem) -> bool {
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
        let (_unit, _unit_guard) = crate::graph::item_arena::ensure_unit();
        let mut ids = ids_from_boxes(std::mem::take(list));
        Self::process_ifs_ids(&mut ids);
        *list = ids_to_boxes(&ids);
    }

    fn process_ifs_ids(list: &mut Vec<ItemId>) {
        let Some(arena) = current_arena() else {
            return;
        };
        let mut i = 0;
        while i < list.len() {
            let id = list[i];
            if is_block_item(arena.borrow().get(id)) {
                let loop_ref = {
                    let arena = arena.borrow();
                    as_loop_item(arena.get(id)).map(|li| li.loop_ref().clone())
                };
                let mut sub_lists: Vec<Vec<ItemId>> = {
                    let mut arena = arena.borrow_mut();
                    block_subs_mut(arena.get_mut(id)).map_or_else(Vec::new, |subs| {
                        subs.iter().map(|s| (**s).clone()).collect()
                    })
                };
                for sub in &mut sub_lists {
                    Self::process_ifs_ids(sub);
                    if let Some(loop_ref) = &loop_ref {
                        Self::check_continue_at_the_end_ids(sub, loop_ref);
                    }
                }
                if !sub_lists.is_empty() {
                    let mut arena = arena.borrow_mut();
                    if let Some(subs) = block_subs_mut(arena.get_mut(id)) {
                        for (dst, src) in subs.into_iter().zip(sub_lists) {
                            *dst = src;
                        }
                    }
                }
            }
            let is_if = arena
                .borrow()
                .get(list[i])
                .as_any()
                .downcast_ref::<IfItem>()
                .is_some();
            if is_if {
                let if_id = list.remove(i);
                Self::process_one_if(if_id, list, i);
                list.insert(i, if_id);
            }
            i += 1;
        }
    }

    /// One if item (Java inline phases of `processIfs`); `list`
    /// currently lacks the if item (logically at index `i`), so
    /// Java index `i+1` maps to Rust index `i`, `i+2` to `i+1`.
    #[expect(clippy::expect_used, reason = "branch lengths checked just above")]
    fn check_continue_at_the_end_ids(commands: &mut Vec<ItemId>, loop_ref: &LoopRef) {
        if commands.is_empty() {
            return;
        }
        let Some(arena) = current_arena() else {
            return;
        };
        let loop_id = loop_ref.borrow().id;
        let mut index = i32::try_from(commands.len()).unwrap_or(i32::MAX) - 1;
        while index >= 0 {
            let item_id = commands[usize::try_from(index).unwrap_or(0)];
            let arena_ref = arena.borrow();
            if arena_ref
                .get(item_id)
                .as_any()
                .downcast_ref::<ContinueItem>()
                .is_some()
                || arena_ref
                    .get(item_id)
                    .as_any()
                    .downcast_ref::<BreakItem>()
                    .is_some()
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
        if !commands.is_empty() {
            let arena_ref = arena.borrow();
            if continue_loop_id(arena_ref.get(*commands.last().expect("checked"))) == Some(loop_id)
            {
                commands.pop();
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
        let (_unit, _unit_guard) = crate::graph::item_arena::ensure_unit();
        let mut ids = ids_from_boxes(std::mem::take(commands));
        Self::check_continue_at_the_end_ids(&mut ids, loop_ref);
        *commands = ids_to_boxes(&ids);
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
        let (arena, _unit_guard) = crate::graph::item_arena::ensure_unit();
        let block_id = arena.borrow_mut().alloc(block_item.clone_box());
        let replacement_id = replacement.map(|item| arena.borrow_mut().alloc(item.clone_box()));
        let qualified = Self::process_sub_blk_ids(block_id, replacement_id);
        *block_item = arena.borrow().take_or_clone(block_id);
        qualified
    }

    fn process_sub_blk_ids(block_id: ItemId, replacement_id: Option<ItemId>) -> bool {
        let Some(arena) = current_arena() else {
            return false;
        };
        let mut sub_lists: Vec<Vec<ItemId>> = {
            let mut arena = arena.borrow_mut();
            block_subs_mut(arena.get_mut(block_id)).map_or_else(Vec::new, |subs| {
                subs.iter().map(|s| (**s).clone()).collect()
            })
        };
        if sub_lists.is_empty() {
            return false;
        }
        let mut all_sub_push = true;
        let mut at_least_one = false;
        for sub in &mut sub_lists {
            if sub.is_empty() {
                continue;
            }
            let mut last_pos = sub.len() - 1;
            let mut has_break = false;
            if arena
                .borrow()
                .get(sub[last_pos])
                .as_any()
                .downcast_ref::<BreakItem>()
                .is_some()
                && sub.len() >= 2
            {
                has_break = true;
                last_pos -= 1;
            }
            if is_block_item(arena.borrow().get(sub[last_pos])) {
                if Self::process_sub_blk_ids(sub[last_pos], replacement_id) {
                    at_least_one = true;
                } else {
                    all_sub_push = false;
                }
            } else if arena
                .borrow()
                .get(sub[last_pos])
                .as_any()
                .downcast_ref::<PushItem>()
                .is_some()
            {
                if let Some(rid) = replacement_id {
                    let push_value = {
                        let arena = arena.borrow();
                        arena
                            .get(sub[last_pos])
                            .as_any()
                            .downcast_ref::<PushItem>()
                            .and_then(|push| {
                                push.value().and_then(|__value_id| {
                                    crate::graph::item_arena::with_item(__value_id, |item| {
                                        crate::graph::graph_target_item::GraphTargetItem::clone_box(
                                            item,
                                        )
                                    })
                                })
                            })
                    };
                    let mut replacement_clone = arena.borrow().get(rid).clone_box();
                    replacement_clone.base_mut().value =
                        push_value.map(crate::graph::item_arena::alloc_current);
                    let new_id = arena.borrow_mut().alloc(replacement_clone);
                    sub[last_pos] = new_id;
                    if has_break {
                        sub.pop();
                    }
                }
                at_least_one = true;
            } else if !is_exit_item(arena.borrow().get(sub[last_pos])) {
                all_sub_push = false;
            }
        }
        let mut arena = arena.borrow_mut();
        if let Some(subs) = block_subs_mut(arena.get_mut(block_id)) {
            for (dst, src) in subs.into_iter().zip(sub_lists) {
                *dst = src;
            }
        }
        all_sub_push && at_least_one
    }
}
