// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `flash/action/swf2/ActionStopSounds`.
//!
//! Documented deviations: `execute` and the `translate`
//! long overload are deferred with the action-model
//! slices (see `action` module doc).

use std::any::Any;

use crate::graph::action::{Action, ActionBase, UTF8_CHARSET};

/// Stop sounds (Java `ActionStopSounds`).
#[derive(Debug, Clone)]
pub struct ActionStopSounds {
    /// Shared action state.
    pub base: ActionBase,
}

impl ActionStopSounds {
    /// Constructs the action (Java constructor).
    #[must_use]
    pub fn new() -> Self {
        Self {
            base: ActionBase::new(0x09, 0, UTF8_CHARSET),
        }
    }
}

impl Default for ActionStopSounds {
    fn default() -> Self {
        Self::new()
    }
}

impl Action for ActionStopSounds {
    fn action_base(&self) -> &ActionBase {
        &self.base
    }

    fn action_base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    fn clone_action(&self) -> Box<dyn Action> {
        Box::new(self.clone())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn java_to_string(&self) -> String {
        "StopSounds".to_string()
    }
}
