// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.amf.amf3.types.XmlType`.

use std::fmt;

use super::Amf3ValueType;

/// AMF3 XML type (Java `XmlType`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct XmlType {
    data: String,
}

impl XmlType {
    /// Constructs from XML text (Java `XmlType(String)`).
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

impl Amf3ValueType for XmlType {}

impl fmt::Display for XmlType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.data)
    }
}
