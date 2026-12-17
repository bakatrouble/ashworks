// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.amf.amf3.NoSerializerExistsException`.
//!
//! Deviation: the Java `cause` chain is dropped; the port
//! carries the class name and the incomplete data built so
//! far (Java `getClassName`/`getIncompleteData`).

use std::fmt;

use super::Amf3Value;

/// No deserializer exists for a class (Java
/// `NoSerializerExistsException`).
#[derive(Debug, Clone, PartialEq)]
pub struct NoSerializerExistsException {
    class_name: String,
    incomplete_data: Option<Amf3Value>,
}

impl NoSerializerExistsException {
    /// Constructs the exception (Java constructor).
    #[must_use]
    pub fn new(class_name: &str, incomplete_data: Option<Amf3Value>) -> Self {
        Self {
            class_name: class_name.to_string(),
            incomplete_data,
        }
    }

    /// Class name (Java `getClassName`).
    #[must_use]
    pub fn get_class_name(&self) -> &str {
        &self.class_name
    }

    /// Incomplete data built so far (Java `getIncompleteData`).
    #[must_use]
    pub const fn get_incomplete_data(&self) -> &Option<Amf3Value> {
        &self.incomplete_data
    }

    /// Consumes the exception, yielding the incomplete data.
    #[must_use]
    pub fn into_incomplete_data(self) -> Option<Amf3Value> {
        self.incomplete_data
    }
}

impl fmt::Display for NoSerializerExistsException {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Cannot read AMF - no deserializer defined for class \"{}\".",
            self.class_name
        )
    }
}

impl std::error::Error for NoSerializerExistsException {}
