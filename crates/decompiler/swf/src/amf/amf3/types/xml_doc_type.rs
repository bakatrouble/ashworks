// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.amf.amf3.types.XmlDocType`.

use std::fmt;

use super::Amf3ValueType;

/// AMF3 XML document type (Java `XmlDocType`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct XmlDocType {
    data: String,
}

impl XmlDocType {
    /// Constructs from XML text (Java `XmlDocType(String)`).
    #[must_use]
    pub fn new(data: String) -> Self {
        Self { data }
    }

    /// XML text (Java `getData`).
    #[must_use]
    pub fn get_data(&self) -> &str {
        &self.data
    }

    /// Sets XML text (Java `setData`).
    pub fn set_data(&mut self, data: String) {
        self.data = data;
    }
}

impl Amf3ValueType for XmlDocType {}

impl fmt::Display for XmlDocType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.data)
    }
}
