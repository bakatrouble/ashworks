// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `flash/action/ActionDebugResolveCleaner.java`:
//! removes paired debugger-resolver wrappers
//! (`delete _global.__resolve` ...
//! `_global.__resolve = _global.__debugResolve`)
//! within straight-line code sections before graph
//! translation.
//!
//! Documented deviations: `CancellableWorker`
//! checks dropped (no interruption model); the
//! arena clones actions at construction (see the
//! `fastactionlist` module doc), so the "expanded
//! pushes retained" outcome is reached through
//! `set_actions` exactly as in Java.

use crate::flash::action::action::Action;
use crate::flash::action::action_list::ActionList;
use crate::flash::action::fastactionlist::FastActionList;
use crate::flash::action::reader::list::container_sizes;
use crate::flash::action::swf4::ActionGetVariable;
use crate::flash::action::swf4::ActionPop;
use crate::flash::action::swf4::push::{ActionPush, PushValue};
use crate::flash::action::swf5::{ActionDelete, ActionGetMember, ActionSetMember};

/// One pattern element (Java pattern `Object[]`
/// mixing `String` literals and `Class` checks).
enum PatternItem {
    /// String literal matched against a 1-value push.
    Literal(&'static str),
    /// Action type check (Java `Class.isInstance`).
    Action(fn(&dyn Action) -> bool),
}

fn is_get_variable(action: &dyn Action) -> bool {
    action
        .as_any()
        .downcast_ref::<ActionGetVariable>()
        .is_some()
}

fn is_delete(action: &dyn Action) -> bool {
    action.as_any().downcast_ref::<ActionDelete>().is_some()
}

fn is_pop(action: &dyn Action) -> bool {
    action.as_any().downcast_ref::<ActionPop>().is_some()
}

fn is_get_member(action: &dyn Action) -> bool {
    action.as_any().downcast_ref::<ActionGetMember>().is_some()
}

fn is_set_member(action: &dyn Action) -> bool {
    action.as_any().downcast_ref::<ActionSetMember>().is_some()
}

const DELETE: &[PatternItem] = &[
    PatternItem::Literal("_global"),
    PatternItem::Action(is_get_variable),
    PatternItem::Literal("__resolve"),
    PatternItem::Action(is_delete),
    PatternItem::Action(is_pop),
];

const RESTORE: &[PatternItem] = &[
    PatternItem::Literal("_global"),
    PatternItem::Action(is_get_variable),
    PatternItem::Literal("__resolve"),
    PatternItem::Literal("_global"),
    PatternItem::Action(is_get_variable),
    PatternItem::Literal("__debugResolve"),
    PatternItem::Action(is_get_member),
    PatternItem::Action(is_set_member),
];

/// Removes paired debugger-resolver wrappers
/// (Java `ActionDebugResolveCleaner`).
pub struct ActionDebugResolveCleaner;

impl ActionDebugResolveCleaner {
    /// Cleans matching wrappers within individual
    /// straight-line sections (Java `clean`).
    ///
    /// Returns whether any wrappers were removed.
    /// The (possibly push-expanded) cleaned list
    /// always replaces the input contents, as in
    /// Java.
    pub fn clean(&self, actions: &mut ActionList) -> bool {
        let mut fast = FastActionList::new(actions);
        fast.expand_pushes();
        let items = fast.live_indices();
        let mut starts: Vec<usize> = Vec::new();
        let mut remove: Vec<usize> = Vec::new();
        let mut i = 0usize;
        while i < items.len() {
            let item = items[i];
            if fast.item(item).is_jump_target() {
                starts.clear();
            }
            if matches_pattern(&fast, &items, i, DELETE) {
                starts.push(i);
                i += DELETE.len() - 1;
            } else if matches_pattern(&fast, &items, i, RESTORE)
                && let Some(start) = starts.pop()
            {
                remove.extend_from_slice(&items[start..start + DELETE.len()]);
                remove.extend_from_slice(&items[i..i + RESTORE.len()]);
                i += RESTORE.len() - 1;
            }
            let item = items[i];
            let action = fast.item(item).action.as_ref();
            if action.is_jump()
                || action.is_branch()
                || action.is_exit()
                || container_sizes(action).is_some()
                || fast.item(item).is_container_last_action()
            {
                starts.clear();
            }
            i += 1;
        }
        for item in &remove {
            fast.remove_item(*item);
        }
        let removed_any = !remove.is_empty();
        // expandPushes also changes the original push
        // instructions; always retain the expanded
        // operands, including when no wrapper matched
        // (Java comment).
        actions.set_actions(fast.to_action_list().actions);
        removed_any
    }
}

/// Java `matches(items, start, pattern)`.
fn matches_pattern(
    fast: &FastActionList,
    items: &[usize],
    start: usize,
    pattern: &[PatternItem],
) -> bool {
    if start + pattern.len() > items.len() {
        return false;
    }
    for (offset, expected) in pattern.iter().enumerate() {
        let item = fast.item(items[start + offset]);
        if (offset > 0 && item.is_jump_target())
            || (offset + 1 < pattern.len() && item.is_container_last_action())
        {
            return false;
        }
        let action = item.action.as_ref();
        match expected {
            PatternItem::Literal(text) => {
                let Some(push) = action.as_any().downcast_ref::<ActionPush>() else {
                    return false;
                };
                if push.values.len() != 1 {
                    return false;
                }
                let matched = match &push.values[0] {
                    PushValue::Str(pooled) => pooled == text,
                    PushValue::Constant(index) => match &push.constant_pool {
                        Some(pool) => pool
                            .get(usize::try_from(index.index).unwrap_or(usize::MAX))
                            .is_some_and(|pooled| pooled == text),
                        None => false,
                    },
                    _ => false,
                };
                if !matched {
                    return false;
                }
            }
            PatternItem::Action(check) => {
                if !check(action) {
                    return false;
                }
            }
        }
    }
    true
}
