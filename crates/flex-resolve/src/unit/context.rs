//! Phase attribute bag (`CompilerContext`).

use std::collections::HashMap;

/// Attribute bag passed between phases. Mirrors
/// `flex2.compiler.CompilerContext` (string attributes + ASC context slot).
#[derive(Debug, Default, Clone)]
pub struct CompilerContext {
    pub attributes: HashMap<String, String>,
    /// Placeholder for ASC's `Context` object reuse across phases.
    pub has_asc_context: bool,
}

impl CompilerContext {
    pub fn set(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.attributes.insert(key.into(), value.into());
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.attributes.get(key).map(String::as_str)
    }
}
