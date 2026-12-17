// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.amf.amf3.types.ByteArrayType`.
//!
//! Note: Java `ByteArrayType` does not implement
//! `Amf3ValueType` (unlike the other heap types); the port
//! keeps that asymmetry.

use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

use crate::flash::amf::amf3::Amf3Value;

/// AMF3 byte array type (Java `ByteArrayType`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ByteArrayType {
    data: Vec<u8>,
}

impl ByteArrayType {
    /// Constructs from bytes (Java `ByteArrayType(byte[])`).
    #[must_use]
    pub fn new(data: Vec<u8>) -> Self {
        Self { data }
    }

    /// Byte array data (Java `getData`).
    #[must_use]
    pub fn get_data(&self) -> &[u8] {
        &self.data
    }
}

impl fmt::Display for ByteArrayType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let value = Amf3Value::ByteArray(Rc::new(RefCell::new(self.clone())));
        write!(
            f,
            "{}",
            crate::flash::exporters::amf::amf3::amf_to_string(&value)
        )
    }
}
