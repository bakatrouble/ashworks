// SPDX-License-Identifier: LGPL-3.0-or-later
//! Construction-time container/jump resolution of
//! `FastActionList` (Java `getContainerLastActions` /
//! `getJumps` initializers).

use crate::flash::action::action::Action;
use crate::flash::action::action_list::ActionList;
use crate::flash::action::swf4::jump_if::{ActionIf, ActionJump};

use super::fast_action_list::FastActionList;

impl FastActionList {
    fn near_address(actions: &[Box<dyn Action>], address: i64, next: bool) -> i64 {
        let (mut min, mut max) = (0i64, i64::try_from(actions.len()).unwrap_or(i64::MAX) - 1);
        while max >= min {
            let mid = usize::try_from(i64::midpoint(min, max)).unwrap_or(0);
            let mid_value = actions.get(mid).map_or(0, |a| a.get_address());
            if mid_value == address {
                return address;
            }
            if mid_value < address {
                min = i64::try_from(mid).unwrap_or(i64::MAX) + 1;
            } else {
                max = i64::try_from(mid).unwrap_or(i64::MAX) - 1;
            }
        }
        if next {
            usize::try_from(min)
                .ok()
                .and_then(|i| actions.get(i))
                .map_or(-1, |a| a.get_address())
        } else if max >= 0 {
            usize::try_from(max)
                .ok()
                .and_then(|i| actions.get(i))
                .map_or(-1, |a| a.get_address())
        } else {
            -1
        }
    }

    fn index_by_address(actions: &[Box<dyn Action>], address: i64) -> Option<usize> {
        actions.iter().position(|a| a.get_address() == address)
    }

    pub(super) fn init_container_last_actions(&mut self, source: &ActionList) {
        let Some(first) = self.first else {
            return;
        };
        let indices = self.live_indices();
        let _ = first;
        for index in indices {
            let Some((header, sizes)) = self.items[index].action.container_window() else {
                continue;
            };
            let mut end_address = self.items[index].action.get_address() + header;
            let mut lasts: Vec<Option<usize>> = Vec::new();
            for size in sizes {
                end_address += size;
                let last_address = Self::near_address(&source.actions, end_address - 1, false);
                let resolved = if last_address == -1 {
                    None
                } else {
                    // Construction inserted source actions
                    // in order, so source index == arena
                    // index here.
                    Self::index_by_address(&source.actions, last_address)
                };
                lasts.push(resolved);
            }
            self.set_container_last_actions(index, lasts);
        }
    }

    pub(super) fn init_jumps(&mut self, source: &ActionList) {
        let indices = self.live_indices();
        for index in indices {
            let action = &self.items[index].action;
            let any = action.as_any();
            let mut target: i64 = -1;
            if let Some(if_action) = any.downcast_ref::<ActionIf>() {
                target = if_action.get_target_address();
            } else if let Some(jump) = any.downcast_ref::<ActionJump>() {
                target = jump.get_target_address();
            } else if let Some(store_size) = super::operations::store_size_of(action.as_ref()) {
                let mut target_index =
                    Self::index_by_address(&source.actions, self.items[index].action.get_address());
                let mut resolved: Option<usize> = None;
                for _ in 0..=store_size {
                    let Some(current) = target_index else {
                        break;
                    };
                    let next_address = source.actions[current].get_address()
                        + i64::from(source.actions[current].get_total_action_length());
                    target_index = Self::index_by_address(&source.actions, next_address);
                    resolved = target_index;
                    if target_index.is_none() {
                        break;
                    }
                }
                self.set_jump_target(index, resolved);
                continue;
            }
            if target >= 0 {
                let resolved = Self::index_by_address(&source.actions, target);
                self.set_jump_target(index, resolved);
            }
        }
    }
}
