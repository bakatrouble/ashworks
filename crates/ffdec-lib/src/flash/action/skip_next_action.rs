// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `flash/action/SkipNextAction.java`: marker
//! interface for actions after which the next action is
//! skipped during `actionsPartToTree` translation.
//!
//! Upstream implementors are the castlecrashers profile
//! actions (unported); the registry below is empty until
//! they land, so the `parts_to_tree` branch is inert
//! (port registry pattern, as with `is_jump_action`).

use std::any::{Any, TypeId};

/// Marker trait (Java `SkipNextAction` interface).
pub trait SkipNextAction {}

/// Concrete types implementing `SkipNextAction` (empty
/// until the castlecrashers profile actions port).
static SKIP_NEXT_TYPE_IDS: &[TypeId] = &[];

/// Whether the item is a skip-next action (Java
/// `instanceof SkipNextAction`).
#[must_use]
pub fn is_skip_next_action(item: &dyn Any) -> bool {
    SKIP_NEXT_TYPE_IDS.contains(&item.type_id())
}
