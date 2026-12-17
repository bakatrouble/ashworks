// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.ecma.ObjectType`.
//!
//! The Java anonymous-subclass `toString()` overrides
//! (`ThisAVM2Item` basic-object `"[object <class>]"`,
//! `GlobalAVM2Item` `"global"`) are modeled with an
//! explicit display string fixed at construction.
//! `EMPTY_OBJECT` is a shared per-thread singleton,
//! preserving Java `==` identity for execute checks.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::flash::EcmaValue;
use crate::graph::model::callable::Callable;

/// ECMA object value (Java `ObjectType`).
#[derive(Debug, Clone, PartialEq)]
pub struct ObjectType {
    attributes: HashMap<String, EcmaValue>,
    display: String,
}

impl ObjectType {
    /// Constructs an object with attributes (Java
    /// `ObjectType(Map)`; plain `toString` is
    /// `"[object Object]"`).
    #[must_use]
    pub fn new(attributes: HashMap<String, EcmaValue>) -> Self {
        Self {
            attributes,
            display: "[object Object]".to_string(),
        }
    }

    /// Constructs an object with a custom `toString`
    /// (Java anonymous subclass override).
    #[must_use]
    pub fn with_display(attributes: HashMap<String, EcmaValue>, display: String) -> Self {
        Self {
            attributes,
            display,
        }
    }

    /// The empty object singleton (Java
    /// `EMPTY_OBJECT`; identity preserved per thread —
    /// `Rc` values cannot live in a static, so this
    /// mirrors the port's thread-local cache precedent).
    #[must_use]
    pub fn empty_object() -> Rc<Self> {
        thread_local! {
            static EMPTY_OBJECT: RefCell<Option<Rc<ObjectType>>> = const { RefCell::new(None) };
        }
        EMPTY_OBJECT.with(|cell| {
            let mut slot = cell.borrow_mut();
            slot.get_or_insert_with(|| Rc::new(Self::new(HashMap::new())))
                .clone()
        })
    }

    /// Sets an attribute (Java `setAttribute`).
    pub fn set_attribute(&mut self, name: String, value: EcmaValue) {
        self.attributes.insert(name, value);
    }

    /// Attribute names (Java `getAttributeNames`).
    pub fn get_attribute_names(&self) -> impl Iterator<Item = &String> {
        self.attributes.keys()
    }

    /// Gets an attribute; absent yields `Undefined`
    /// (Java `getAttribute`).
    #[must_use]
    pub fn get_attribute(&self, name: &str) -> EcmaValue {
        self.attributes
            .get(name)
            .cloned()
            .unwrap_or(EcmaValue::Undefined)
    }

    /// Java `toString()` result for this object.
    #[must_use]
    pub fn display_string(&self) -> &str {
        &self.display
    }

    /// Java `getTypeName` (`"Object"`).
    #[must_use]
    pub fn type_name(&self) -> &'static str {
        "Object"
    }

    /// Java `valueOf`: `EcmaScript.toNumber(toString())`.
    #[must_use]
    pub fn value_of_number(&self) -> f64 {
        EcmaValue::Str(self.display.clone()).to_number()
    }
}

impl Callable for ObjectType {
    fn call_named(&self, method_name: &str, _args: &[EcmaValue]) -> Option<EcmaValue> {
        // Java call(String, List): toString/valueOf only,
        // everything else Undefined (marked `//?` upstream).
        match method_name {
            "toString" => Some(EcmaValue::Str(self.display.clone())),
            "valueOf" => Some(EcmaValue::Number(self.value_of_number())),
            _ => Some(EcmaValue::Undefined),
        }
    }

    fn call(&self, _args: &[EcmaValue]) -> Option<EcmaValue> {
        Some(EcmaValue::Undefined)
    }
}
