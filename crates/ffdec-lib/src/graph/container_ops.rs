// SPDX-License-Identifier: LGPL-3.0-or-later
//! Container action size/header helpers (Java
//! `GraphSourceItemContainer` size queries over the
//! four container action types): graph-layer data
//! shared by the action-list fixup/mutation passes.

use crate::graph::action::Action;
use crate::graph::action_special::ActionDeobfuscateJump;
use crate::graph::action_wire::swf4::jump_if::ActionJump;
use crate::graph::action_wire::swf5::ActionWith;
use crate::graph::action_wire::swf5::field::ActionDefineFunction;
use crate::graph::action_wire::swf7::field::ActionDefineFunction2;
use crate::graph::action_wire::swf7::try_action::ActionTry;

/// Container part sizes (Java `getContainerSizes`).
pub(crate) fn container_sizes(action: &dyn Action) -> Option<Vec<i64>> {
    let any = action.as_any();
    any.downcast_ref::<ActionDefineFunction>()
        .map(ActionDefineFunction::get_container_sizes)
        .or_else(|| {
            any.downcast_ref::<ActionWith>()
                .map(ActionWith::get_container_sizes)
        })
        .or_else(|| {
            any.downcast_ref::<ActionDefineFunction2>()
                .map(ActionDefineFunction2::get_container_sizes)
        })
        .or_else(|| {
            any.downcast_ref::<ActionTry>()
                .map(ActionTry::get_container_sizes)
        })
}

/// Sets one container part size (Java
/// `setContainerSize`).
pub(crate) fn set_container_size(action: &mut dyn Action, index: usize, size: i64) {
    let size32 = i32::try_from(size).unwrap_or(i32::MAX);
    let any = action.as_any_mut();
    if let Some(df) = any.downcast_mut::<ActionDefineFunction>() {
        df.code_size = size32;
    } else if let Some(w) = any.downcast_mut::<ActionWith>() {
        w.code_size = size32;
    } else if let Some(df2) = any.downcast_mut::<ActionDefineFunction2>() {
        df2.code_size = size32;
    } else if let Some(try_action) = any.downcast_mut::<ActionTry>() {
        match index {
            0 => try_action.try_size = size,
            1 if try_action.catch_block_flag => try_action.catch_size = size,
            1 | 2 => try_action.finally_size = size,
            _ => {}
        }
    }
}

/// Header size for container actions (Java
/// `GraphSourceItemContainer.getHeaderSize`, which is
/// `getBytesLength()`: content bytes (header only, body
/// excluded) plus the action header). Non-containers
/// report their total length.
pub(crate) fn header_len(action: &dyn Action) -> i64 {
    if container_sizes(action).is_some() {
        i64::from(
            action
                .action_base()
                .bytes_length_for(action.content_bytes_length()),
        )
    } else {
        i64::from(action.get_total_action_length())
    }
}

pub(crate) fn is_jump_action(action: &dyn Action) -> bool {
    let any = action.as_any();
    any.downcast_ref::<ActionJump>().is_some()
        || any.downcast_ref::<ActionDeobfuscateJump>().is_some()
}
