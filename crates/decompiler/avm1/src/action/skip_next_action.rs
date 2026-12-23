// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `flash/action/SkipNextAction.java`: marker
//! interface for actions after which the next action is
//! skipped during `actionsPartToTree` translation.
//!
//! Upstream implementors are the castlecrashers profile
//! actions (ported in 6e-83), so the `parts_to_tree`
//! skip-next branch is live for hand-built profile
//! action lists (port registry pattern, as with
//! `is_jump_action`).

use std::any::{Any, TypeId};

use super::profile::castlecrashers::{
    ActionPushDefineLocal, ActionPushGetMember, ActionPushGetVariable, ActionPushGetVariable2,
    ActionPushSetMember, ActionToBoolean,
};

/// Marker trait (Java `SkipNextAction` interface).
pub trait SkipNextAction {}

/// Concrete types implementing `SkipNextAction` (the
/// castlecrashers profile actions, 6e-83).
static SKIP_NEXT_TYPE_IDS: &[TypeId] = &[
    TypeId::of::<ActionToBoolean>(),
    TypeId::of::<ActionPushGetVariable>(),
    TypeId::of::<ActionPushGetVariable2>(),
    TypeId::of::<ActionPushGetMember>(),
    TypeId::of::<ActionPushSetMember>(),
    TypeId::of::<ActionPushDefineLocal>(),
];

/// Whether the item is a skip-next action (Java
/// `instanceof SkipNextAction`).
#[must_use]
pub fn is_skip_next_action(item: &dyn Any) -> bool {
    SKIP_NEXT_TYPE_IDS.contains(&item.type_id())
}
