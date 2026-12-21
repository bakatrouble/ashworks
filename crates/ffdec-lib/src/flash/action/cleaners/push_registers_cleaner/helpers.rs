// SPDX-License-Identifier: LGPL-3.0-or-later
//! Shared helpers of
//! `ActionDefineFunctionPushRegistersCleaner`
//! (Java private helpers of the cleaner class).

use crate::flash::action::action::{Action, ActionBase};
use crate::flash::action::swf4::jump_if::ActionJump;
use crate::flash::action::swf4::push::{ActionPush, PushValue};
use crate::flash::action::swf5::register::{ActionReturn, ActionStoreRegister};
use crate::graph::graph_source_item::GraphSourceItem;

/// Snapshot of the action before the finish part
/// (Java `actionBeforeFinishPart` reference; only
/// its classification is consulted later).
pub(super) enum BeforeFinish {
    /// Single `undefined` push (Java identity check;
    /// port enum unit variant is equivalent).
    PushUndefined,
    /// A return (already a return; nothing to add).
    Return,
    /// A jump (targets elsewhere; nothing to add).
    Jump,
    /// Anything else (may be another returned value).
    Other,
}

pub(super) fn snapshot_before_finish(action: &dyn Action) -> BeforeFinish {
    if let Some(push) = action.as_any().downcast_ref::<ActionPush>()
        && push.values.len() == 1
        && push.values[0] == PushValue::Undefined
    {
        return BeforeFinish::PushUndefined;
    }
    if action.as_any().downcast_ref::<ActionReturn>().is_some() {
        return BeforeFinish::Return;
    }
    if action.as_any().downcast_ref::<ActionJump>().is_some() {
        return BeforeFinish::Jump;
    }
    BeforeFinish::Other
}

/// Converts a Java-style signed index to `usize`
/// (negative/out-of-range clamps to 0; cleaner
/// indices are bounds-checked before use).
pub(super) fn usize_at(index: i32) -> usize {
    usize::try_from(index).unwrap_or(0)
}

/// Whether the optional action is of type `T`.
pub(super) fn is_action<T: 'static>(action: Option<&dyn Action>) -> bool {
    action.is_some_and(|action| action.as_any().downcast_ref::<T>().is_some())
}

/// Register number of a `StoreRegister` action.
pub(super) fn store_register_number(action: &dyn Action) -> Option<i32> {
    action
        .as_any()
        .downcast_ref::<ActionStoreRegister>()
        .map(|store| store.register_number)
}

/// Cloned push values of a `Push` action.
pub(super) fn push_values(action: &dyn Action) -> Option<std::rc::Rc<[PushValue]>> {
    action
        .as_any()
        .downcast_ref::<ActionPush>()
        .map(|push| push.values.clone())
}

/// A `Return` inheriting virtual address/file
/// offset from the replaced action (Java sets both
/// fields on the fresh `ActionReturn`).
pub(super) fn return_like(original: &dyn Action) -> ActionReturn {
    let mut replacement = ActionReturn::new();
    replacement.set_virtual_address(original.get_virtual_address());
    replacement.base.file_offset = original.get_file_offset();
    replacement
}

/// Builds a push action from values (Java
/// `new ActionPush(values, charset)`).
pub(super) fn push_with_values(values: Vec<PushValue>, charset: &str) -> ActionPush {
    let content_len: i32 = values.iter().map(PushValue::content_bytes_length).sum();
    ActionPush {
        base: ActionBase::new(0x96, content_len, charset),
        values: std::rc::Rc::from(values),
        replacement: None,
        constant_pool: None,
    }
}
