// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.types.Float4`
//! (42 lines: a fixed four-float vector; the Java class
//! has no `toString` override).

/// Float4 value (Java `Float4`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Float4 {
    /// Component values (Java `values` field).
    pub values: [f32; 4],
}

impl Float4 {
    /// Constructs from four components (Java
    /// `Float4(float, float, float, float)`).
    #[must_use]
    pub fn new(value1: f32, value2: f32, value3: f32, value4: f32) -> Self {
        Self {
            values: [value1, value2, value3, value4],
        }
    }

    /// Constructs from a slice (Java
    /// `Float4(float[])`; `None` stands in for the
    /// Java `IllegalArgumentException` on
    /// null/short input).
    #[must_use]
    pub fn from_slice(values: &[f32]) -> Option<Self> {
        if values.len() < 4 {
            return None;
        }
        Some(Self {
            values: [values[0], values[1], values[2], values[3]],
        })
    }
}
