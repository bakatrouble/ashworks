// SPDX-License-Identifier: LGPL-3.0-or-later
//! Reachable-flag passes of `FastActionList` (Java
//! `updateReachableFlags` and the unreachable-count
//! queries).

use std::collections::VecDeque;

use crate::flash::action::swf4::jump_if::ActionJump;

use super::fast_action_list::FastActionList;
use super::operations::is_action_store;

impl FastActionList {
    /// Unreachable count with optional jump shortcut
    /// (Java `getUnreachableActionCount(jump, target)`).
    #[must_use]
    pub fn get_unreachable_action_count(&mut self, jump: usize, jump_target: Option<usize>) -> i32 {
        if self.first.is_none() {
            return 0;
        }
        let size = i32::try_from(self.size).unwrap_or(i32::MAX);
        let mut count = size
            - i32::try_from(self.update_reachable_flags(Some(jump), jump_target))
                .unwrap_or(i32::MAX);
        if self.items[jump].reachable != 0 {
            count += 1;
            self.items[jump].reachable = 0;
        }
        count
    }

    /// Unreachable count with the direct-counting
    /// shortcut (Java 3-arg overload).
    #[must_use]
    pub fn get_unreachable_action_count_fast(
        &mut self,
        jump: usize,
        jump_target: Option<usize>,
        all_actions_reachable: bool,
    ) -> i32 {
        if all_actions_reachable
            && let Some(target) = jump_target
            && jump != target
        {
            if self.items[jump]
                .action
                .as_any()
                .downcast_ref::<ActionJump>()
                .is_some()
                && let Some(chain) = self.jump_chain_removal_count(jump, target)
            {
                return chain;
            }
            let mut item = jump;
            let mut count: i32 = 0;
            let mut reached_target = false;
            while item != target {
                if item == usize::MAX
                    || count >= i32::try_from(self.size).unwrap_or(i32::MAX)
                    || self.items[item].action.is_exit()
                    || self.items[item].action.is_branch()
                    || self.items[item].action.is_jump()
                    || self.items[item].action.container_window().is_some()
                    || is_action_store(self.items[item].action.as_ref())
                    || self.items[item].is_container_last_action()
                    || (item != jump
                        && (self.items[item].is_jump_target()
                            || self.items[self.items[item].prev].is_container_last_action()))
                {
                    break;
                }
                count += 1;
                item = self.items[item].next;
                if Some(item) == self.first {
                    break;
                }
                if item == target {
                    reached_target = true;
                }
            }
            if reached_target || item == target {
                return count;
            }
        }
        self.get_unreachable_action_count(jump, jump_target)
    }

    fn jump_chain_removal_count(&mut self, source: usize, target: usize) -> Option<i32> {
        let mut previous = source;
        let mut item = self.items[source].jump_target?;
        let mut removed: i32 = 1;
        let mut removable = true;
        let mut steps = 0usize;
        while item != target {
            if item == source || steps >= self.size {
                return None;
            }
            self.items[item]
                .action
                .as_any()
                .downcast_ref::<ActionJump>()?;
            let prev = self.items[item].prev;
            if removable
                && Some(item) != self.first
                && !self.items[prev].is_container_last_action()
                && (self.items[prev].action.is_exit()
                    || self.items[prev]
                        .action
                        .as_any()
                        .downcast_ref::<ActionJump>()
                        .is_some())
                && self.items[item].jumps_here_size() == 1
                && self.items[item].jumps_here.contains(&previous)
            {
                removed += 1;
            } else {
                removable = false;
            }
            previous = item;
            item = self.items[item].jump_target?;
            steps += 1;
        }
        Some(removed)
    }

    /// Clears reachable flags (Java `clearReachableFlags`).
    pub fn clear_reachable_flags(&mut self) {
        for index in self.live_indices() {
            self.items[index].reachable = 0;
        }
    }

    /// Sets excluded flags (Java `setExcludedFlags`).
    pub fn set_excluded_flags(&mut self, value: bool) {
        for index in self.live_indices() {
            self.items[index].excluded = value;
        }
    }

    /// Reachable-flag sweep (Java `updateReachableFlags`);
    /// returns the processed count.
    pub fn update_reachable_flags(
        &mut self,
        jump: Option<usize>,
        jump_target: Option<usize>,
    ) -> usize {
        let Some(first) = self.first else {
            return 0;
        };
        self.clear_reachable_flags();
        self.items[first].reachable = 1;
        let mut pending: VecDeque<usize> = VecDeque::new();
        pending.push_back(first);
        let mut processed = 0usize;
        while let Some(item) = pending.pop_front() {
            processed += 1;
            self.items[item].reachable = 2;
            if Some(item) == jump {
                enqueue_reachable(&mut self.items, jump_target, &mut pending);
                continue;
            }
            let (is_exit, is_jump, is_container, next, jump_target_of, container_lasts) = {
                let action = &self.items[item].action;
                (
                    action.is_exit(),
                    action.as_any().downcast_ref::<ActionJump>().is_some(),
                    action.container_window().is_some(),
                    self.items[item].next,
                    self.items[item].jump_target,
                    self.items[item]
                        .container_last_actions
                        .clone()
                        .unwrap_or_default(),
                )
            };
            if !is_exit && !is_jump {
                enqueue_reachable(&mut self.items, Some(next), &mut pending);
            }
            if is_container {
                for last in container_lasts.iter().flatten() {
                    let after_last = self.items[*last].next;
                    enqueue_reachable(&mut self.items, Some(after_last), &mut pending);
                }
            }
            enqueue_reachable(&mut self.items, jump_target_of, &mut pending);
        }
        processed
    }
}

fn enqueue_reachable(
    items: &mut [super::action_item::FastActionItem],
    index: Option<usize>,
    pending: &mut VecDeque<usize>,
) {
    if let Some(idx) = index
        && items[idx].reachable == 0
    {
        items[idx].reachable = 1;
        pending.push_back(idx);
    }
}
