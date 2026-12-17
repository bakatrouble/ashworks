// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `flash/action/ActionScriptWith.java`: a
//! `with` block scope in the execute runtime.
//!
//! Documented deviation: Java types the wrapped
//! object as `ActionScriptObject`; the port
//! stores a `ScriptValue` so `DisplayObject` /
//! `Stage` values keep their identity (both are
//! `ActionScriptObject` subclasses upstream).

use super::local_data_area::ScriptValue;

/// A `with` block scope (Java
/// `ActionScriptWith`).
#[derive(Debug, Clone)]
pub struct ActionScriptWith {
    /// Object used in the with block (Java `obj`).
    pub obj: ScriptValue,
    /// Start address of the with block (Java
    /// `startAddr`).
    pub start_addr: i64,
    /// Length of the with block (Java `length`).
    pub length: i64,
}

impl ActionScriptWith {
    /// Constructs a with scope (Java constructor).
    #[must_use]
    pub fn new(obj: ScriptValue, start_addr: i64, length: i64) -> Self {
        Self {
            obj,
            start_addr,
            length,
        }
    }
}
