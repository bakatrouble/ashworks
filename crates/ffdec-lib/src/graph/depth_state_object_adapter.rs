// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `flash/action/DepthStateObjectAdapter.java`:
//! wraps a `DepthState` as an ActionScript
//! object (upstream body is a TODO stub).

use crate::flash::timeline::depth_state::DepthState;

use super::action_script_object::ActionScriptObject;

/// Adapter for a `DepthState` (Java
/// `DepthStateObjectAdapter`).
#[derive(Debug, Clone)]
pub struct DepthStateObjectAdapter {
    /// Base object state (Java superclass fields).
    pub object: ActionScriptObject,
    /// Wrapped depth state (Java `ds`).
    pub ds: DepthState,
}

impl DepthStateObjectAdapter {
    /// Constructs the adapter (Java constructor).
    #[must_use]
    pub fn new(ds: DepthState) -> Self {
        Self {
            object: ActionScriptObject::new(),
            ds,
        }
    }
}
