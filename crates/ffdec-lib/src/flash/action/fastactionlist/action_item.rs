// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `flash/action/fastactionlist/ActionItem.java`:
//! one node of the circular doubly-linked fast action
//! list.
//!
//! Documented deviations (Rust ownership):
//! - Nodes live in the `FastActionList` arena; `prev` /
//!   `next` / jump targets are arena indices instead of
//!   object references (a single-item list self-loops, as
//!   upstream).
//! - Cross-node mutations (`setJumpTarget` and friends)
//!   are `FastActionList` methods taking the node index.

use crate::flash::action::action::Action;

/// Action in the fast action list (Java `ActionItem`).
pub struct FastActionItem {
    /// Action (Java `action`).
    pub action: Box<dyn Action>,
    /// Previous arena index (Java `prev`).
    pub prev: usize,
    /// Next arena index (Java `next`).
    pub next: usize,
    /// Jump target arena index (Java `jumpTarget`).
    pub jump_target: Option<usize>,
    /// Items jumping here (Java `jumpsHere`, insertion
    /// order kept here where Java uses a HashSet).
    pub jumps_here: Vec<usize>,
    /// Containers this item is a last action of (Java
    /// `lastActionOf`).
    pub last_action_of: Vec<usize>,
    /// Container last actions per part (Java
    /// `containerLastActions`; `None` = unset, entries
    /// may be unresolved).
    pub container_last_actions: Option<Vec<Option<usize>>>,
    /// Reachable flag: 0 unreachable, 1 enqueued, 2
    /// processed (Java `reachable`).
    pub reachable: i32,
    /// Excluded flag (Java `excluded`).
    pub excluded: bool,
}

impl FastActionItem {
    /// Constructs a node (Java constructor; links are
    /// wired by the list insert).
    #[must_use]
    pub fn new(action: Box<dyn Action>) -> Self {
        Self {
            action,
            prev: 0,
            next: 0,
            jump_target: None,
            jumps_here: Vec::new(),
            last_action_of: Vec::new(),
            container_last_actions: None,
            reachable: 0,
            excluded: false,
        }
    }

    /// Whether this action is a jump target (Java
    /// `isJumpTarget`).
    #[must_use]
    pub fn is_jump_target(&self) -> bool {
        !self.jumps_here.is_empty()
    }

    /// Number of jumps here (Java `jumpsHereSize`).
    #[must_use]
    pub fn jumps_here_size(&self) -> usize {
        self.jumps_here.len()
    }

    /// Whether this is a container last action (Java
    /// `isContainerLastAction`).
    #[must_use]
    pub fn is_container_last_action(&self) -> bool {
        !self.last_action_of.is_empty()
    }

    /// Jump target index (Java `getJumpTarget`).
    #[must_use]
    pub fn get_jump_target(&self) -> Option<usize> {
        self.jump_target
    }

    /// Container last actions (Java
    /// `getContainerLastActions`).
    #[must_use]
    pub fn get_container_last_actions(&self) -> Option<&[Option<usize>]> {
        self.container_last_actions.as_deref()
    }

    /// Excluded flag (Java `isExcluded`).
    #[must_use]
    pub fn is_excluded(&self) -> bool {
        self.excluded
    }
}

impl std::fmt::Debug for FastActionItem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FastActionItem")
            .field("action", &self.action.java_to_string())
            .field("prev", &self.prev)
            .field("next", &self.next)
            .field("jump_target", &self.jump_target)
            .field("reachable", &self.reachable)
            .field("excluded", &self.excluded)
            .finish_non_exhaustive()
    }
}
