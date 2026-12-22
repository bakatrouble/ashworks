// SPDX-License-Identifier: LGPL-3.0-or-later
//! Collection parameter serialization (Java
//! `ComponentCollectionConverter.Result.serialize`,
//! `ComponentCollectionConverter.java:53-94`).
//! The graph-pattern `read` recognition landed
//! as the `read` submodule graft over the parallel
//! `ComponentCollectionResult` type, whose
//! insertion-ordered rows preserve Java
//! `LinkedHashMap` column order through
//! `serialize`; this module's `CollectionResult`
//! keeps the XFL converter's `BTreeMap` row shape.

pub mod read;
pub mod read_rows;

use std::collections::BTreeMap;

/// Recognized collection value (Java `Result`).
#[derive(Debug, Clone, PartialEq)]
pub struct CollectionResult {
    /// Provider class name.
    pub provider_class: String,
    /// Item class name.
    pub item_class: String,
    /// Row values in column order.
    pub rows: Vec<BTreeMap<String, String>>,
}

impl CollectionResult {
    /// Serialize against a Collection schema
    /// (Java `serialize`, lines 58-93).
    #[must_use]
    pub fn serialize(&self, schema: &ComponentParameter) -> Option<String> {
        if schema.parameter_type != "Collection" {
            return None;
        }
        let header: Vec<&str> = schema.default_value.split(", ").collect();
        if header.len() != 5 || self.provider_class != header[0] || self.item_class != header[1] {
            return None;
        }
        if self.rows.is_empty() {
            return Some(schema.default_value.clone());
        }
        let columns: Vec<String> = self.rows[0].keys().cloned().collect();
        let mut values: Vec<String> = vec![
            header[0].to_string(),
            header[1].to_string(),
            header[2].to_string(),
            columns.len().to_string(),
        ];
        for column in &columns {
            values.push(column.clone());
            values.push("5".to_string()); // CS6 String column
            values.push(String::new());
            values.push(String::new());
        }
        values.push(self.rows.len().to_string());
        for row in &self.rows {
            if row.keys().collect::<Vec<_>>() != columns.iter().collect::<Vec<_>>() {
                return None;
            }
            for column in &columns {
                let value = &row[column];
                // Keep unsupported multiline values in the original initializer.
                if value.contains('\n') || value.contains('\r') {
                    return None;
                }
                values.push(
                    value
                        .replace('&', "&amp;")
                        .replace('<', "&lt;")
                        .replace('>', "&gt;")
                        .replace('"', "&quot;")
                        .replace(',', "&amp;#2C"),
                );
            }
        }
        Some(values.join(", "))
    }
}

use crate::flash::xfl::component_definition::ComponentParameter;
pub use read::ComponentCollectionResult;
