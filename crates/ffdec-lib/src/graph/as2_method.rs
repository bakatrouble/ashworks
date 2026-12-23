// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `flash/action/as2/Method.java`: the AS2 method
//! trait (`Method implements Trait`).

use crate::graph::as2_trait::Trait;

/// Method trait (Java `Method`).
#[derive(Debug, Clone)]
pub struct Method {
    is_static: bool,
    name: String,
    return_type: String,
    class_name: String,
}

impl Method {
    /// Constructs a method trait (Java constructor).
    #[must_use]
    pub fn new(is_static: bool, name: &str, return_type: &str, class_name: &str) -> Self {
        Self {
            is_static,
            name: name.to_string(),
            return_type: return_type.to_string(),
            class_name: class_name.to_string(),
        }
    }

    /// Return type (Java `getReturnType`).
    #[must_use]
    pub fn get_return_type(&self) -> String {
        self.return_type.clone()
    }
}

impl Trait for Method {
    fn is_static(&self) -> bool {
        self.is_static
    }

    fn get_name(&self) -> String {
        self.name.clone()
    }

    fn get_type(&self) -> String {
        "Function".to_string()
    }

    fn get_call_type(&self) -> Option<String> {
        Some(self.return_type.clone())
    }

    fn get_class_name(&self) -> String {
        self.class_name.clone()
    }

    fn trait_to_string(&self) -> String {
        format!(
            "{}function {}: {}",
            if self.is_static { "static " } else { "" },
            self.name,
            self.return_type
        )
    }
}

impl std::fmt::Display for Method {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.trait_to_string())
    }
}
