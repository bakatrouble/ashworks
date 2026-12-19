// SPDX-License-Identifier: LGPL-3.0-or-later
//! Intermediate JS-like tree of the port of
//! `com.jpexs.decompiler.flash.importers.amf.amf3.Amf3Importer`
//! (Java inner classes `JsObject`/`JsArray`/
//! `ReferencedObjectType`).
//!
//! Deviation: containers sit behind `Rc<RefCell<…>>` so the
//! importer's reference sharing matches Java object identity.

use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

use crate::flash::amf::amf3::types::basic_type::BasicType;
use crate::flash::importers::amf::amf_parse_exception::AmfParseException;

/// Intermediate parsed value (Java `Object` in the importer).
#[derive(Debug, Clone)]
pub enum JsValue {
    /// Java `String`.
    Str(String),
    /// Java `Long`.
    Int(i64),
    /// Java `Double`.
    Double(f64),
    /// Java `Boolean`.
    Bool(bool),
    /// Java `BasicType` singleton.
    Basic(BasicType),
    /// Java `ReferencedObjectType` (`#id` / typed Reference).
    Ref(String),
    /// Java `JsArray`.
    Array(Rc<RefCell<Vec<JsValue>>>),
    /// Java `JsObject`.
    Object(Rc<RefCell<JsObject>>),
}

impl JsValue {
    fn container_ptr(&self) -> Option<usize> {
        match self {
            Self::Array(values) => Some(Rc::as_ptr(values).cast::<u8>() as usize),
            Self::Object(object) => Some(Rc::as_ptr(object).cast::<u8>() as usize),
            _ => None,
        }
    }

    /// Structural equality with container identity (Java
    /// `ListMap` key equality over default-`equals` types).
    #[must_use]
    pub fn js_eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Str(a), Self::Str(b)) | (Self::Ref(a), Self::Ref(b)) => a == b,
            (Self::Int(a), Self::Int(b)) => a == b,
            (Self::Double(a), Self::Double(b)) => a == b,
            (Self::Bool(a), Self::Bool(b)) => a == b,
            (Self::Basic(a), Self::Basic(b)) => a == b,
            (Self::Array(_), Self::Array(_)) | (Self::Object(_), Self::Object(_)) => {
                self.container_ptr() == other.container_ptr() && self.container_ptr().is_some()
            }
            _ => false,
        }
    }
}

impl PartialEq for JsValue {
    fn eq(&self, other: &Self) -> bool {
        self.js_eq(other)
    }
}

impl fmt::Display for JsValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Str(text) => write!(f, "{text}"),
            Self::Int(value) => write!(f, "{value}"),
            Self::Double(value) => write!(f, "{value}"),
            Self::Bool(value) => write!(f, "{value}"),
            Self::Basic(basic) => write!(f, "{basic}"),
            Self::Ref(key) => write!(f, "#{key}"),
            Self::Array(values) => {
                write!(f, "[")?;
                for (index, value) in values.borrow().iter().enumerate() {
                    if index > 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{value}")?;
                }
                write!(f, "]")
            }
            Self::Object(object) => write!(f, "{}", object.borrow()),
        }
    }
}

/// Java `JsObject` (insertion-ordered string-keyed map in
/// practice; keys are general `JsValue`s as in Java).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct JsObject {
    entries: Vec<(JsValue, JsValue)>,
}

impl JsObject {
    /// Constructs empty.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    /// Entry count.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Entries in insertion order.
    #[must_use]
    pub fn entries(&self) -> &[(JsValue, JsValue)] {
        &self.entries
    }

    /// Mutable entries.
    pub fn entries_mut(&mut self) -> &mut Vec<(JsValue, JsValue)> {
        &mut self.entries
    }

    /// Value for key (Java `get`).
    #[must_use]
    pub fn get(&self, key: &JsValue) -> Option<JsValue> {
        self.entries
            .iter()
            .find(|(entry_key, _)| entry_key.js_eq(key))
            .map(|(_, value)| value.clone())
    }

    /// Whether key present (Java `containsKey`).
    #[must_use]
    pub fn contains_key(&self, key: &JsValue) -> bool {
        self.entries
            .iter()
            .any(|(entry_key, _)| entry_key.js_eq(key))
    }

    /// Inserts or replaces (Java `put`; position preserved,
    /// `LinkedHashMap` semantics).
    pub fn put(&mut self, key: JsValue, value: JsValue) {
        if let Some((_, existing)) = self
            .entries
            .iter_mut()
            .find(|(entry_key, _)| entry_key.js_eq(&key))
        {
            *existing = value;
            return;
        }
        self.entries.push((key, value));
    }

    /// Removes a key (Java `remove`).
    pub fn remove(&mut self, key: &JsValue) -> Option<JsValue> {
        let position = self
            .entries
            .iter()
            .position(|(entry_key, _)| entry_key.js_eq(key))?;
        Some(self.entries.remove(position).1)
    }

    /// Keys in insertion order (Java `keySet`).
    #[must_use]
    pub fn key_set(&self) -> Vec<JsValue> {
        self.entries.iter().map(|(key, _)| key.clone()).collect()
    }

    /// String keys in insertion order (Java `stringKeys`).
    #[must_use]
    pub fn string_keys(&self) -> Vec<String> {
        self.entries
            .iter()
            .filter_map(|(key, _)| match key {
                JsValue::Str(text) => Some(text.clone()),
                _ => None,
            })
            .collect()
    }

    /// String-keyed entries (Java `getStringMapped`).
    #[must_use]
    pub fn get_string_mapped(&self) -> Vec<(String, JsValue)> {
        self.entries
            .iter()
            .filter_map(|(key, value)| match key {
                JsValue::Str(text) => Some((text.clone(), value.clone())),
                _ => None,
            })
            .collect()
    }

    /// Required value with type check (Java `getRequired`).
    pub fn get_required(
        &self,
        key: &str,
        required_type: &str,
    ) -> Result<JsValue, AmfParseException> {
        let key_value = JsValue::Str(key.to_string());
        if !self.contains_key(&key_value) {
            return Err(AmfParseException::new(&format!("\"{key}\" is missing"), 0));
        }
        let value = self
            .get(&key_value)
            .unwrap_or(JsValue::Basic(BasicType::Unknown));
        let type_matches = match required_type {
            "String" => matches!(value, JsValue::Str(_)),
            "Long" => matches!(value, JsValue::Int(_)),
            "JsObject" => matches!(value, JsValue::Object(_)),
            "JsArray" => matches!(value, JsValue::Array(_)),
            "Boolean" => matches!(value, JsValue::Bool(_)),
            _ => true,
        };
        if !type_matches {
            return Err(AmfParseException::new(
                &format!("\"{key}\" value must be of type {required_type}"),
                0,
            ));
        }
        Ok(value)
    }

    /// Required string (Java `getString`).
    pub fn get_string(&self, key: &str) -> Result<String, AmfParseException> {
        match self.get_required(key, "String")? {
            JsValue::Str(text) => Ok(text),
            _ => Ok(String::new()),
        }
    }

    /// Required boolean (Java `getBoolean`).
    pub fn get_boolean(&self, key: &str) -> Result<bool, AmfParseException> {
        match self.get_required(key, "Boolean")? {
            JsValue::Bool(value) => Ok(value),
            _ => Ok(false),
        }
    }

    /// Required long (Java `getLong`).
    pub fn get_long(&self, key: &str) -> Result<i64, AmfParseException> {
        match self.get_required(key, "Long")? {
            JsValue::Int(value) => Ok(value),
            _ => Ok(0),
        }
    }

    /// Required object node (Java `getJsObject`).
    pub fn get_js_object(&self, key: &str) -> Result<Rc<RefCell<JsObject>>, AmfParseException> {
        match self.get_required(key, "JsObject")? {
            JsValue::Object(object) => Ok(object),
            _ => Ok(Rc::new(RefCell::new(JsObject::new()))),
        }
    }

    /// Required array node (Java `getJsArray`).
    pub fn get_js_array(&self, key: &str) -> Result<Rc<RefCell<Vec<JsValue>>>, AmfParseException> {
        match self.get_required(key, "JsArray")? {
            JsValue::Array(array) => Ok(array),
            _ => Ok(Rc::new(RefCell::new(Vec::new()))),
        }
    }

    /// Typed string array (Java `getJsArrayOfString`).
    pub fn get_js_array_of_string(&self, key: &str) -> Result<Vec<String>, AmfParseException> {
        let mut ret: Vec<String> = Vec::new();
        for value in self.get_js_array(key)?.borrow().iter() {
            match value {
                JsValue::Str(text) => ret.push(text.clone()),
                other => {
                    return Err(AmfParseException::new(&format!("Not String: {other}"), 0));
                }
            }
        }
        Ok(ret)
    }

    /// Typed int array (Java `getJsArrayOfInt`).
    pub fn get_js_array_of_int(&self, key: &str) -> Result<Vec<i64>, AmfParseException> {
        self.get_js_array_of_long(key, "int")
    }

    /// Typed uint array (Java `getJsArrayOfUint`).
    pub fn get_js_array_of_uint(&self, key: &str) -> Result<Vec<i64>, AmfParseException> {
        self.get_js_array_of_long(key, "uint")
    }

    /// Typed number array (Java `getJsArrayOfNumber`).
    #[expect(
        clippy::cast_precision_loss,
        reason = "Java (double)(long) widening cast"
    )]
    pub fn get_js_array_of_number(&self, key: &str) -> Result<Vec<f64>, AmfParseException> {
        let mut ret: Vec<f64> = Vec::new();
        for value in self.get_js_array(key)?.borrow().iter() {
            match value {
                JsValue::Int(item) => ret.push(*item as f64),
                JsValue::Double(item) => ret.push(*item),
                other => {
                    return Err(AmfParseException::new(&format!("Not a Number: {other}"), 0));
                }
            }
        }
        Ok(ret)
    }

    fn get_js_array_of_long(
        &self,
        key: &str,
        value_type: &str,
    ) -> Result<Vec<i64>, AmfParseException> {
        let mut ret: Vec<i64> = Vec::new();
        for value in self.get_js_array(key)?.borrow().iter() {
            let item = match value {
                JsValue::Int(item) => *item,
                other => {
                    return Err(AmfParseException::new(
                        &format!("Not an Integer value: {other}"),
                        0,
                    ));
                }
            };
            if value_type == "uint" && item < 0 {
                return Err(AmfParseException::new(
                    &format!("Not an Unsigned Integer value: {value}"),
                    0,
                ));
            }
            ret.push(item);
        }
        Ok(ret)
    }
}

impl fmt::Display for JsObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Java JsObject.toString: "{" key ":?,\r\n" ... "}"
        write!(f, "{{")?;
        for (key, _) in &self.entries {
            write!(f, "{key}:?,\r\n")?;
        }
        write!(f, "}}")
    }
}
