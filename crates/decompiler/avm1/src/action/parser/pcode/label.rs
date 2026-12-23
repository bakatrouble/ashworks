// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `flash/action/parser/pcode/Label.java`: a pcode
//! label definition (name + address assigned by the parser).

/// Label (Java `Label`, `Label.java:24-33`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Label {
    /// Label name, without the trailing colon (Java `name`).
    pub name: String,
    /// Address (Java `address`, `long` assigned by
    /// `ASMParser.parse` as it walks actions).
    pub address: i64,
}

impl Label {
    /// Constructs the label (Java `(name, address)`
    /// constructor, `Label.java:30-33`).
    #[must_use]
    pub fn new(name: &str, address: i64) -> Self {
        Self {
            name: name.to_string(),
            address,
        }
    }
}
