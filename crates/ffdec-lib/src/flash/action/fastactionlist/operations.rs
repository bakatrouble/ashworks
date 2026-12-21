// SPDX-License-Identifier: LGPL-3.0-or-later
//! Bulk operations of `FastActionList` (Java
//! `expandPushes` and the `remove*` / reachable passes,
//! plus the `update*` renumbering pipeline).
//!
//! Documented deviation: `toArray` / `toArray(T[])`
//! upstream fill the array then return `null` (preserved
//! bug); the port exposes `to_action_vec` instead.

use crate::flash::action::action::Action;
use crate::flash::action::action_list::ActionList;
use crate::flash::action::reader::list::{header_len, set_container_size};
use crate::flash::action::special::ActionUnknown;
use crate::flash::action::swf4::jump_if::{ActionIf, ActionJump};
use crate::flash::action::swf4::push::{ActionPush, PushValue};

use super::fast_action_list::FastActionList;

impl FastActionList {
    fn circular_from_first(&self) -> Vec<usize> {
        self.live_indices()
    }

    /// Expands multi-value pushes into single-value
    /// pushes (Java `expandPushes`).
    pub fn expand_pushes(&mut self) {
        let Some(first) = self.first else {
            return;
        };
        let charset = self.get_charset().to_string();
        let mut item = first;
        loop {
            let is_push = self.items[item]
                .action
                .as_any()
                .downcast_ref::<ActionPush>()
                .is_some_and(|push| push.values.len() > 1);
            if is_push {
                let original = item;
                let values: std::rc::Rc<[PushValue]> = self.items[item]
                    .action
                    .as_any()
                    .downcast_ref::<ActionPush>()
                    .map_or_default(|push| push.values.clone());
                let constant_pool = self.items[item]
                    .action
                    .as_any()
                    .downcast_ref::<ActionPush>()
                    .and_then(|push| push.constant_pool.clone());
                for value in values.iter().skip(1) {
                    let content_len = value.content_bytes_length();
                    let new_push = ActionPush {
                        base: crate::flash::action::action::ActionBase::new(
                            0x96,
                            content_len,
                            &charset,
                        ),
                        values: std::rc::Rc::from(vec![value.clone()]),
                        replacement: None,
                        constant_pool: constant_pool.clone(),
                    };
                    self.insert_item_after(Some(item), Box::new(new_push));
                    item = self.items[item].next;
                }
                if let Some(push) = self.items[original]
                    .action
                    .as_any_mut()
                    .downcast_mut::<ActionPush>()
                {
                    push.values = std::rc::Rc::from(&push.values[..1]);
                }
            }
            item = self.items[item].next;
            if item == first {
                break;
            }
        }
    }

    /// Removes unknown actions (Java
    /// `removeUnknownActions`).
    ///
    /// The wrap check reads the live `first`
    /// (Java iterator `hasNext` compares against
    /// `list.first()` each step; caching it here
    /// looped forever when the first item was
    /// itself removed — found by the 6e-82
    /// deobfuscator tests).
    pub fn remove_unknown_actions(&mut self) {
        let Some(first) = self.first else {
            return;
        };
        let mut item = first;
        loop {
            if self.items[item]
                .action
                .as_any()
                .downcast_ref::<ActionUnknown>()
                .is_some()
            {
                let Some(next) = self.remove_item(item) else {
                    return;
                };
                item = next;
                continue;
            }
            item = self.items[item].next;
            if Some(item) == self.first {
                break;
            }
        }
    }

    /// Removes zero jumps (Java `removeZeroJumps`).
    pub fn remove_zero_jumps(&mut self) {
        let Some(first) = self.first else {
            return;
        };
        let mut item = first;
        loop {
            let is_zero_jump = self.items[item]
                .action
                .as_any()
                .downcast_ref::<ActionJump>()
                .is_some()
                && self.items[item].jump_target == Some(self.items[item].next)
                && self.items[item].jump_target != self.first;
            if is_zero_jump {
                let Some(next) = self.remove_item(item) else {
                    return;
                };
                item = next;
                continue;
            }
            item = self.items[item].next;
            if Some(item) == self.first {
                break;
            }
        }
    }

    /// Removes unreachable actions (Java
    /// `removeUnreachableActions`).
    pub fn remove_unreachable_actions(&mut self) {
        let Some(first) = self.first else {
            return;
        };
        self.update_reachable_flags(None, None);
        let indices = self.circular_from_first();
        for index in indices {
            if self.items[index].reachable == 0 {
                self.remove_jump_target(index);
            }
        }
        let mut item = first;
        loop {
            if self.items[item].reachable == 0 {
                let Some(next) = self.remove_item(item) else {
                    return;
                };
                item = next;
                continue;
            }
            item = self.items[item].next;
            if Some(item) == self.first {
                break;
            }
        }
    }

    /// Removes included (non-excluded) actions (Java
    /// `removeIncludedActions` — upstream removes
    /// `!excluded` items, preserved as written).
    pub fn remove_included_actions(&mut self) {
        let Some(mut item) = self.first else {
            return;
        };
        loop {
            if !self.items[item].excluded {
                let Some(next) = self.remove_item(item) else {
                    return;
                };
                item = next;
                continue;
            }
            item = self.items[item].next;
            if Some(item) == self.first {
                break;
            }
        }
    }

    /// Nearest preceding container item (Java
    /// `getContainer`).
    #[must_use]
    pub fn get_container(&self, mut item: usize) -> Option<usize> {
        let first = self.first?;
        while !is_container_action(self.items[item].action.as_ref()) && item != first {
            item = self.items[item].prev;
        }
        if is_container_action(self.items[item].action.as_ref()) {
            Some(item)
        } else {
            None
        }
    }

    /// Renumbering pipeline (Java `updateActions`).
    #[must_use]
    pub fn update_actions(&mut self) -> ActionList {
        // Java renumbers the shared action objects after
        // collecting them; the port renumbers the arena
        // first, then clones into the result (clone
        // deviation, see the module doc).
        self.update_addresses_and_lengths();
        self.update_jumps();
        self.update_action_stores();
        self.update_container_sizes();
        ActionList {
            actions: self
                .live_indices()
                .iter()
                .map(|index| self.items[*index].action.clone_action())
                .collect(),
            charset: self.get_charset().to_string(),
            version: self.version,
            deobfuscation_mode: 0,
            file_data: Vec::new(),
        }
    }

    fn update_addresses_and_lengths(&mut self) {
        let indices = self.live_indices();
        let Some(first) = indices.first().copied() else {
            return;
        };
        let mut address = self.items[first].action.get_address();
        for index in indices {
            self.items[index].action.set_address(address);
            let content = self.items[index].action.content_bytes_length();
            self.items[index]
                .action
                .action_base_mut()
                .update_length(content);
            address += i64::from(self.items[index].action.get_total_action_length());
        }
    }

    fn update_jumps(&mut self) {
        let Some(first) = self.first else {
            return;
        };
        let end_address = self.items[self.items[first].prev].action.get_address();
        for index in self.live_indices() {
            let target_address = self.items[index].jump_target.map_or(end_address, |target| {
                self.items[target].action.get_address()
            });
            let action_addr = self.items[index].action.get_address();
            let total = i64::from(self.items[index].action.get_total_action_length());
            let offset = i32::try_from(target_address - action_addr - total).unwrap_or(i32::MAX);
            if let Some(if_action) = self.items[index]
                .action
                .as_any_mut()
                .downcast_mut::<ActionIf>()
            {
                if_action.set_jump_offset(offset);
            } else if let Some(jump) = self.items[index]
                .action
                .as_any_mut()
                .downcast_mut::<ActionJump>()
            {
                jump.set_jump_offset(offset);
            }
        }
    }

    fn update_action_stores(&mut self) {
        for index in self.live_indices() {
            if !is_action_store(self.items[index].action.as_ref()) {
                continue;
            }
            let after_store = self.items[index].jump_target;
            let mut store: Vec<Box<dyn Action>> = Vec::new();
            let mut current = self.items[index].next;
            loop {
                if Some(current) == self.first || Some(current) == after_store {
                    break;
                }
                store.push(self.items[current].action.clone_action());
                current = self.items[current].next;
            }
            set_action_store(self.items[index].action.as_mut(), store);
        }
    }

    fn update_container_sizes(&mut self) {
        for index in self.live_indices() {
            if !is_container_action(self.items[index].action.as_ref()) {
                continue;
            }
            let lasts = self.items[index]
                .container_last_actions
                .clone()
                .unwrap_or_default();
            let mut start = self.items[index].action.get_address()
                + header_len(self.items[index].action.as_ref());
            for (part, last) in lasts.iter().enumerate() {
                let Some(last_idx) = last else {
                    continue;
                };
                let last_action = &self.items[*last_idx].action;
                let length = last_action.get_address()
                    + i64::from(last_action.get_total_action_length())
                    - start;
                set_container_size(self.items[index].action.as_mut(), part, length);
                start += length;
            }
        }
    }
}

fn is_container_action(action: &dyn Action) -> bool {
    action.container_window().is_some()
}

pub(super) fn is_action_store(action: &dyn Action) -> bool {
    store_size_of(action).is_some()
}

pub(super) fn store_size_of(action: &dyn Action) -> Option<i32> {
    let any = action.as_any();
    any.downcast_ref::<crate::flash::action::swf3::ActionWaitForFrame>()
        .map(crate::flash::action::special::ActionStore::get_store_size)
        .or_else(|| {
            any.downcast_ref::<crate::flash::action::swf4::wait::ActionWaitForFrame2>()
                .map(crate::flash::action::special::ActionStore::get_store_size)
        })
}

fn set_action_store(action: &mut dyn Action, store: Vec<Box<dyn Action>>) {
    let any = action.as_any_mut();
    if let Some(wait) = any.downcast_mut::<crate::flash::action::swf3::ActionWaitForFrame>() {
        crate::flash::action::special::ActionStore::set_store(wait, store);
    } else if let Some(wait2) =
        any.downcast_mut::<crate::flash::action::swf4::wait::ActionWaitForFrame2>()
    {
        crate::flash::action::special::ActionStore::set_store(wait2, store);
    }
}
