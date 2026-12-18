// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `flash/action/InvalidActionException.java`:
//! raised when an action's declared length is malformed.

/// Invalid action (Java `InvalidActionException`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, thiserror::Error)]
#[error("Invalid action")]
pub struct InvalidActionException;
