// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.amf.amf3.UnsupportedValueTypeException`.

use std::fmt;

/// Unsupported value type (Java
/// `UnsupportedValueTypeException`): either an unknown marker
/// (read side) or an unsupported value class (write side).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnsupportedValueTypeException {
    marker: Option<i32>,
    class_name: Option<String>,
}

impl UnsupportedValueTypeException {
    /// Constructs from an unsupported marker (Java
    /// `(int marker)` constructor).
    #[must_use]
    pub const fn from_marker(marker: i32) -> Self {
        Self {
            marker: Some(marker),
            class_name: None,
        }
    }

    /// Constructs from an unsupported class name (Java
    /// `(Class cls)` constructor; the port records the simple
    /// class name the Java message uses).
    #[must_use]
    pub fn from_class(class_name: &str) -> Self {
        Self {
            marker: None,
            class_name: Some(class_name.to_string()),
        }
    }

    /// Unsupported marker, if any (Java `getMarker`).
    #[must_use]
    pub const fn get_marker(&self) -> Option<i32> {
        self.marker
    }

    /// Unsupported class simple name, if any (Java
    /// `getUnsupportedClass`).
    #[must_use]
    pub fn get_unsupported_class(&self) -> Option<&str> {
        self.class_name.as_deref()
    }
}

impl fmt::Display for UnsupportedValueTypeException {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(marker) = self.marker {
            write!(f, "Unsupported type of value - marker: 0x{marker:x}")
        } else if let Some(class_name) = &self.class_name {
            write!(f, "Unsupported type of value - class: {class_name}")
        } else {
            write!(f, "Unsupported type of value")
        }
    }
}

impl std::error::Error for UnsupportedValueTypeException {}
