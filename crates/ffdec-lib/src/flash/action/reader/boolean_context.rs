// SPDX-License-Identifier: LGPL-3.0-or-later
//! Bounded known-boolean suffix analysis for the
//! mode-1 (deobfuscation) reader (Java
//! `ActionListReader.BooleanReadContext` /
//! `PendingRead` / `updateReadBooleans`; split from
//! `list.rs` for the <400-line layout limit).

use std::collections::HashMap;

use crate::flash::action::action::Action;
use crate::flash::action::swf4::ActionNot;
use crate::flash::action::swf4::ActionPop;
use crate::flash::action::swf4::jump_if::{ActionIf, ActionJump};
use crate::flash::action::swf4::push::{ActionPush, PushValue};
use crate::flash::action::swf5::ActionPushDuplicate;
use crate::flash::action::swf5::ActionStackSwap;
use crate::flash::action::swf5::field::ActionConstantPool;

/// Pending jump-queue entry with its known
/// boolean stack suffix (Java `PendingRead`;
/// `None` stack = no boolean context).
pub(crate) type PendingRead = (i64, Option<Vec<Option<bool>>>);

/// Bounded known boolean suffix analysis (Java
/// `BooleanReadContext`): merges per-address
/// input stacks, widening to unknown (`None`
/// elements) on disagreement; revisits happen
/// whenever an input becomes less precise.
pub(crate) struct BooleanReadContext {
    inputs: HashMap<i64, Vec<Option<bool>>>,
    pub(crate) root_pending: Vec<PendingRead>,
    pub(crate) root_started: bool,
    /// Set when unsupported control flow (store /
    /// skip-next actions) is seen; caller falls
    /// back to the plain read (Java
    /// `unsupportedControlFlow`).
    pub unsupported: bool,
}

impl BooleanReadContext {
    /// Fresh context (Java constructor).
    #[must_use]
    pub fn new() -> Self {
        Self {
            inputs: HashMap::new(),
            root_pending: Vec::new(),
            root_started: false,
            unsupported: false,
        }
    }

    /// Merges an input stack at `address`
    /// (Java `merge`); `None` means unchanged
    /// (stop the walk).
    pub(crate) fn merge(
        &mut self,
        address: i64,
        stack: Vec<Option<bool>>,
    ) -> Option<Vec<Option<bool>>> {
        match self.inputs.get(&address) {
            None => {
                self.inputs.insert(address, stack.clone());
                Some(stack)
            }
            Some(previous) => {
                let size = previous.len().min(stack.len());
                let mut merged: Vec<Option<bool>> = Vec::with_capacity(size);
                for i in (1..=size).rev() {
                    let old_value = previous.get(previous.len() - i).copied().flatten();
                    let new_value = stack.get(stack.len() - i).copied().flatten();
                    merged.push(if old_value.is_some() && old_value == new_value {
                        old_value
                    } else {
                        None
                    });
                }
                if merged == *previous {
                    None
                } else {
                    self.inputs.insert(address, merged.clone());
                    Some(merged)
                }
            }
        }
    }
}

impl Default for BooleanReadContext {
    fn default() -> Self {
        Self::new()
    }
}

pub(crate) fn pop_read_boolean(stack: &mut Vec<Option<bool>>) -> Option<bool> {
    stack.pop().flatten()
}

fn push_read_boolean(stack: &mut Vec<Option<bool>>, value: Option<bool>) {
    // A dropped prefix remains unknown; bounding
    // the suffix ensures loops reach a fixed
    // point (Java comment).
    if stack.len() == 16 {
        stack.remove(0);
    }
    stack.push(value);
}

pub(crate) fn update_read_booleans(action: &dyn Action, stack: &mut Vec<Option<bool>>) {
    let any = action.as_any();
    if let Some(push) = any.downcast_ref::<ActionPush>() {
        for value in push.values.iter() {
            let known = match value {
                PushValue::Bool(flag) => Some(*flag),
                _ => None,
            };
            push_read_boolean(stack, known);
        }
    } else if any.downcast_ref::<ActionNot>().is_some() {
        let value = pop_read_boolean(stack);
        push_read_boolean(stack, value.map(|flag| !flag));
    } else if any.downcast_ref::<ActionPop>().is_some() {
        pop_read_boolean(stack);
    } else if any.downcast_ref::<ActionPushDuplicate>().is_some() {
        let top = stack.last().copied().unwrap_or(None);
        push_read_boolean(stack, top);
    } else if any.downcast_ref::<ActionStackSwap>().is_some() && stack.len() >= 2 {
        let top = stack.len() - 1;
        stack.swap(top, top - 1);
    } else if any.downcast_ref::<ActionIf>().is_none()
        && any.downcast_ref::<ActionJump>().is_none()
        && any.downcast_ref::<ActionConstantPool>().is_none()
    {
        stack.clear();
    }
}
