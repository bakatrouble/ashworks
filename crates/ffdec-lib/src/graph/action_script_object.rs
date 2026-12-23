// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `flash/action/ActionScriptObject.java`:
//! the runtime object model for the AS1/2
//! execute interpreter (`LocalDataArea`) and the
//! action deobfuscator.
//!
//! Documented deviations: Java `Object` values
//! port as `ScriptValue` (see `script_value`
//! module doc); `members` (Java `LinkedHashMap`)
//! ports as insertion-ordered pairs; `clone()`
//! (Java shallow `Object.clone`) ports as a
//! derived clone (object members stay shared via
//! `Rc` cells); path splitting drops trailing
//! empty segments like Java `String.split`.

use std::collections::HashMap;

use super::local_data_area::ScriptValue;
use super::script_value::clear_object_like;

/// Represents an ActionScript object (Java
/// `ActionScriptObject`).
#[derive(Debug, Clone)]
pub struct ActionScriptObject {
    /// Indexed properties (Java `properties`).
    pub properties: HashMap<i32, ScriptValue>,
    /// Named members in insertion order (Java
    /// `members`, a `LinkedHashMap`).
    pub members: Vec<(String, ScriptValue)>,
    /// Extended object (Java `extendsObj`).
    pub extends_obj: Option<ScriptValue>,
    /// Implemented objects (Java `implementsObjs`).
    pub implements_objs: Vec<ScriptValue>,
}

impl Default for ActionScriptObject {
    fn default() -> Self {
        Self::new()
    }
}

impl ActionScriptObject {
    /// Constructs an empty object (Java constructor).
    #[must_use]
    pub fn new() -> Self {
        Self {
            properties: HashMap::new(),
            members: Vec::new(),
            extends_obj: None,
            implements_objs: Vec::new(),
        }
    }

    /// Clears all members of the object (recursing
    /// into object-valued members; Java
    /// `clearMembers`).
    pub fn clear_members(&mut self) {
        for (_, member) in &self.members {
            clear_object_like(member);
        }
        self.members.clear();
    }

    /// Clears all properties (Java
    /// `clearProperties`).
    pub fn clear_properties(&mut self) {
        self.properties.clear();
    }

    /// Clears members and properties (Java
    /// `clear`).
    pub fn clear(&mut self) {
        self.clear_members();
        self.clear_properties();
    }

    /// Implemented objects (Java
    /// `getImplementsObjs`).
    #[must_use]
    pub fn get_implements_objs(&self) -> &[ScriptValue] {
        &self.implements_objs
    }

    /// Sets implemented objects (Java
    /// `setImplementsObjs`).
    pub fn set_implements_objs(&mut self, implements_objs: Vec<ScriptValue>) {
        self.implements_objs = implements_objs;
    }

    /// Sets the extended object (Java
    /// `setExtendsObj`).
    pub fn set_extends_obj(&mut self, extends_obj: Option<ScriptValue>) {
        self.extends_obj = extends_obj;
    }

    /// The extended object (Java `getExtendsObj`).
    #[must_use]
    pub fn get_extends_obj(&self) -> &Option<ScriptValue> {
        &self.extends_obj
    }

    /// Member names in insertion order (Java
    /// `enumerate`).
    #[must_use]
    pub fn enumerate(&self) -> Vec<String> {
        self.members.iter().map(|(name, _)| name.clone()).collect()
    }

    /// Own members as pairs (Java `getOwnMembers`
    /// read-only view; port returns a snapshot).
    #[must_use]
    pub fn get_own_members(&self) -> Vec<(String, ScriptValue)> {
        self.members.clone()
    }

    /// Sets a member by literal name (Java
    /// `setOwnMember`).
    pub fn set_own_member(&mut self, name: &str, value: ScriptValue) {
        if let Some(existing) = self.members.iter_mut().find(|(n, _)| n == name) {
            existing.1 = value;
        } else {
            self.members.push((name.to_string(), value));
        }
    }

    /// Whether the object has state outside its own
    /// members (Java `hasNonLiteralState`).
    #[must_use]
    pub fn has_non_literal_state(&self) -> bool {
        !self.properties.is_empty()
            || self.extends_obj.is_some()
            || !self.implements_objs.is_empty()
    }

    /// Sets an indexed property (Java
    /// `setProperty`).
    pub fn set_property(&mut self, index: i32, value: ScriptValue) {
        self.properties.insert(index, value);
    }

    /// Gets an indexed property, `undefined` when
    /// absent (Java `getProperty`).
    #[must_use]
    pub fn get_property(&self, index: i32) -> ScriptValue {
        self.properties
            .get(&index)
            .cloned()
            .unwrap_or_else(ScriptValue::undefined)
    }

    /// Member on this object only (Java
    /// `getThisMember`); `None` where Java returns
    /// `null`.
    #[must_use]
    pub fn get_this_member(&self, name: &str) -> Option<ScriptValue> {
        self.members
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, value)| value.clone())
    }

    /// Removes an own member by literal name.
    pub fn remove_own_member(&mut self, name: &str) {
        self.members.retain(|(n, _)| n != name);
    }

    /// Whether an own member exists.
    #[must_use]
    pub fn has_own_member(&self, name: &str) -> bool {
        self.members.iter().any(|(n, _)| n == name)
    }
}
