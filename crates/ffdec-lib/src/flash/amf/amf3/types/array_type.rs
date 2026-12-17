// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.amf.amf3.types.ArrayType`.

use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

use crate::flash::amf::amf3::Amf3Value;
use crate::flash::amf::amf3::list_map::ListMap;
use crate::flash::amf::amf3::with_sub_values::WithSubValues;

use super::Amf3ValueType;

/// AMF3 array type (Java `ArrayType`).
#[derive(Debug, Clone, PartialEq)]
pub struct ArrayType {
    dense_values: Vec<Amf3Value>,
    associative_values: ListMap<String, Amf3Value>,
}

impl ArrayType {
    /// Constructs with associative values (Java
    /// `ArrayType(Map)` constructor).
    #[must_use]
    pub fn with_associative(associative_values: ListMap<String, Amf3Value>) -> Self {
        Self {
            dense_values: Vec::new(),
            associative_values,
        }
    }

    /// Constructs with dense values (Java `ArrayType(List)`
    /// constructor).
    #[must_use]
    pub fn with_dense(dense_values: Vec<Amf3Value>) -> Self {
        Self {
            dense_values,
            associative_values: ListMap::new(),
        }
    }

    /// Constructs with both parts (Java
    /// `ArrayType(List, Map)` constructor).
    #[must_use]
    pub fn new(
        dense_values: Vec<Amf3Value>,
        associative_values: ListMap<String, Amf3Value>,
    ) -> Self {
        Self {
            dense_values,
            associative_values,
        }
    }

    /// Dense values (Java `getDenseValues`).
    #[must_use]
    pub fn get_dense_values(&self) -> Vec<Amf3Value> {
        self.dense_values.clone()
    }

    /// Sets dense values (Java `setDenseValues`).
    pub fn set_dense_values(&mut self, dense_values: Vec<Amf3Value>) {
        self.dense_values = dense_values;
    }

    /// Replaces a dense value (Java `setDense`); returns the
    /// previous value. Panics on out-of-range index, mirroring
    /// Java `List.set` bounds behavior.
    pub fn set_dense(&mut self, key: usize, value: Amf3Value) -> Amf3Value {
        std::mem::replace(&mut self.dense_values[key], value)
    }

    /// Puts an associative value (Java `putAssociative`).
    pub fn put_associative(&mut self, key: &str, value: Amf3Value) -> Option<Amf3Value> {
        self.associative_values.put(key.to_string(), value)
    }

    /// Associative values (Java `getAssociativeValues`).
    #[must_use]
    pub fn get_associative_values(&self) -> ListMap<String, Amf3Value> {
        self.associative_values.clone()
    }

    /// Associative value for `key` (Java `getAssociative`).
    #[must_use]
    pub fn get_associative(&self, key: &str) -> Option<&Amf3Value> {
        self.associative_values.get(&key.to_string())
    }

    /// Dense value at `index`, or `None` out of range (Java
    /// `getDense` returns null).
    #[must_use]
    pub fn get_dense(&self, index: usize) -> Option<&Amf3Value> {
        self.dense_values.get(index)
    }

    /// Associative keys in insertion order (Java
    /// `associativeKeySet`).
    #[must_use]
    pub fn associative_key_set(&self) -> Vec<String> {
        self.associative_values.key_set()
    }

    /// Sets associative values (Java `setAssociativeValues`).
    pub fn set_associative_values(&mut self, associative_values: ListMap<String, Amf3Value>) {
        self.associative_values = associative_values;
    }
}

impl WithSubValues for ArrayType {
    fn get_sub_values(&self) -> Vec<Amf3Value> {
        let mut ret: Vec<Amf3Value> = Vec::new();
        for key in self.associative_values.key_set() {
            ret.push(Amf3Value::Str(key));
        }
        ret.extend(self.associative_values.values_cloned());
        ret.extend(self.dense_values.iter().cloned());
        ret
    }
}

impl Amf3ValueType for ArrayType {}

impl fmt::Display for ArrayType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let value = Amf3Value::Array(Rc::new(RefCell::new(self.clone())));
        write!(
            f,
            "{}",
            crate::flash::exporters::amf::amf3::amf_to_string(&value)
        )
    }
}
