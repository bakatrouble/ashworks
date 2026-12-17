// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `flash/action/InvalidActionException.java`:
//! raised when an action's declared length is malformed.

/// Invalid action (Java `InvalidActionException`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct InvalidActionException;

impl std::fmt::Display for InvalidActionException {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Invalid action")
    }
}

impl std::error::Error for InvalidActionException {}
