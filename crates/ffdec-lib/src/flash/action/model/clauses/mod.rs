// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.flash.action.model.clauses`
//! — block clause items (class/interface/for-in/if-frame-loaded/
//! loop base/tell-target/try/with).
//!
//! Documented deviations:
//! - `Action.getWithoutGlobal` is pure here (Java mutates
//!   the chain in place; the port rebuilds an owned clone).
//! - Writer formatting flags (`spaceBeforeParentheses*`)
//!   are dropped (no plain-core equivalents).
//! - `ClassActionItem` traits use `(key, value)` pairs
//!   (Java `MyEntry` unported; value may be absent).
//! - `ClassActionItem` uninitialized-var detection's
//!   `isThis` check reads the parser/script
//!   `VariableActionItem` (ported in 6e-76).
//! - Scope swaps during printing run on a cloned
//!   `LocalData` (the trait signature borrows it).

pub mod class_action_item;
mod class_helpers;
pub mod for_in_action_item;
pub mod if_frame_loaded_action_item;
pub mod interface_action_item;
pub mod loop_action_item;
pub mod tell_target_action_item;
pub mod try_action_item;
pub mod with_action_item;

pub use class_action_item::{ClassActionItem, ClassTraitEntry};
pub use for_in_action_item::ForInActionItem;
pub use if_frame_loaded_action_item::IfFrameLoadedActionItem;
pub use interface_action_item::InterfaceActionItem;
pub use loop_action_item::LoopActionItemBase;
pub use tell_target_action_item::TellTargetActionItem;
pub use try_action_item::TryActionItem;
pub use with_action_item::WithActionItem;

use crate::flash::action::swf4::push::PushValue;
use crate::graph::graph_target_item::GraphTargetItem;

use super::direct_value_action_item::DirectValueActionItem;
use super::get_member_action_item::GetMemberActionItem;
use super::get_variable_action_item::GetVariableActionItem;

/// `_global`-stripped form of a member chain (Java
/// `Action.getWithoutGlobal`): returns an owned clone
/// with the `_global` root replaced by a variable over
/// the innermost member name; other items clone
/// unchanged.
#[must_use]
#[expect(
    unused_assignments,
    reason = "reset ends the arena holder borrow before reassignment"
)]
pub fn without_global(item: &dyn GraphTargetItem) -> Box<dyn GraphTargetItem> {
    // Collect member names outermost-first.
    let mut members: Vec<crate::graph::item_arena::ItemId> = Vec::new();
    let mut current: &dyn GraphTargetItem = item;
    let mut holder: Option<crate::graph::item_arena::ItemRc> = None;
    while let Some(member) = current.as_any().downcast_ref::<GetMemberActionItem>() {
        members.push(member.member_name);
        let object_id = member.object;
        current = item;
        holder = Some(crate::graph::unit_arena::must_rc(object_id));
        if let Some(rc) = holder.as_ref() {
            current = &***rc;
        }
    }
    if members.is_empty() {
        return item.clone_box();
    }
    let Some(variable) = current.as_any().downcast_ref::<GetVariableActionItem>() else {
        return item.clone_box();
    };
    let root_is_global = crate::graph::unit_arena::must_rc(variable.name)
        .as_any()
        .downcast_ref::<DirectValueActionItem>()
        .is_some_and(
            |name_item| matches!(&name_item.value, PushValue::Str(text) if text == "_global"),
        );
    if !root_is_global {
        return item.clone_box();
    }
    // Innermost member (last collected) becomes the
    // root variable name; rebuild outward.
    let Some(innermost) = members.last() else {
        return item.clone_box();
    };
    let mut result: crate::graph::item_arena::ItemId = crate::graph::item_arena::alloc_current(
        Box::new(GetVariableActionItem::new(None, None, *innermost)),
    );
    for member_name in members.iter().rev().skip(1) {
        result = crate::graph::item_arena::alloc_current(Box::new(GetMemberActionItem::new(
            None,
            None,
            result,
            *member_name,
        )));
    }
    crate::graph::item_arena::clone_id(result)
}
