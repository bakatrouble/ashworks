// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `flash/action/as2/Variable.java`: the AS2
//! variable trait (`Variable implements Trait`).

use crate::graph::as2_trait::Trait;

/// Variable trait (Java `Variable`).
#[derive(Debug, Clone)]
pub struct Variable {
    is_static: bool,
    name: String,
    type_: String,
    class_name: String,
}

impl Variable {
    /// Constructs a variable trait (Java constructor).
    #[must_use]
    pub fn new(is_static: bool, name: &str, type_: &str, class_name: &str) -> Self {
        Self {
            is_static,
            name: name.to_string(),
            type_: type_.to_string(),
            class_name: class_name.to_string(),
        }
    }
}

impl Trait for Variable {
    fn is_static(&self) -> bool {
        self.is_static
    }

    fn get_name(&self) -> String {
        self.name.clone()
    }

    fn get_type(&self) -> String {
        self.type_.clone()
    }

    fn get_call_type(&self) -> Option<String> {
        None
    }

    fn get_class_name(&self) -> String {
        self.class_name.clone()
    }

    fn trait_to_string(&self) -> String {
        format!(
            "{}var {}: {}",
            if self.is_static { "static " } else { "" },
            self.name,
            self.type_
        )
    }
}

impl std::fmt::Display for Variable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.trait_to_string())
    }
}
