// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `flash/action/ActionScriptArray.java`: array
//! values in the execute runtime model
//! (extends `ActionScriptObject` — embedded as
//! the first field `object`).
//!
//! Whole-path numeric member dispatch
//! (`getMember("0")` etc.) lives in
//! `script_value::value_get_member` mirroring
//! the Java overrides.

use super::action_script_object::ActionScriptObject;
use super::local_data_area::ScriptValue;

/// An ActionScript array value (Java
/// `ActionScriptArray`).
#[derive(Debug, Clone)]
pub struct ActionScriptArray {
    /// Base object state (Java superclass fields).
    pub object: ActionScriptObject,
    /// Element values (Java `values`).
    pub values: Vec<ScriptValue>,
}

impl Default for ActionScriptArray {
    fn default() -> Self {
        Self::new()
    }
}

impl ActionScriptArray {
    /// Constructs an empty array (Java constructor).
    #[must_use]
    pub fn new() -> Self {
        Self {
            object: ActionScriptObject::new(),
            values: Vec::new(),
        }
    }

    /// Member names plus indices (Java
    /// `enumerate` override).
    #[must_use]
    pub fn enumerate(&self) -> Vec<String> {
        let mut ret = self.object.enumerate();
        for i in 0..self.values.len() {
            ret.push(i.to_string());
        }
        ret
    }

    /// Sets the value at an index, padding with
    /// `undefined` and trimming trailing
    /// undefineds (Java `setValueAtIndex`).
    pub fn set_value_at_index(&mut self, index: i32, value: ScriptValue) {
        if index < 0 {
            return;
        }
        let index = usize::try_from(index).unwrap_or(usize::MAX);
        if index >= self.values.len() {
            while self.values.len() < index {
                self.values.push(ScriptValue::undefined());
            }
            self.values.push(value);
        } else {
            self.values[index] = value;
        }
        self.trim();
    }

    /// Appends an element, including explicit
    /// undefined (Java `appendValue`).
    pub fn append_value(&mut self, value: ScriptValue) {
        self.values.push(value);
    }

    /// Array length including trailing undefined
    /// elements (Java `getLength`).
    #[must_use]
    pub fn get_length(&self) -> i32 {
        i32::try_from(self.values.len()).unwrap_or(i32::MAX)
    }

    /// Trims trailing undefined values (Java
    /// `trim`).
    pub fn trim(&mut self) {
        while self.values.last().is_some_and(ScriptValue::is_undefined) {
            self.values.pop();
        }
    }

    /// Value at an index, `undefined` out of range
    /// (Java `getValueAtIndex`).
    #[must_use]
    pub fn get_value_at_index(&self, index: i32) -> ScriptValue {
        if index < 0 {
            return ScriptValue::undefined();
        }
        let index = usize::try_from(index).unwrap_or(usize::MAX);
        self.values
            .get(index)
            .cloned()
            .unwrap_or_else(ScriptValue::undefined)
    }
}
