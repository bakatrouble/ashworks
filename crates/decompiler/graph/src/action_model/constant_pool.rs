// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.action.model.ConstantPool`:
//! the AS2 constant-pool string list.
//!
//! Documented deviations: none beyond the port's clone
//! rules (Java shares the list reference).

/// AS2 constant pool (Java `ConstantPool`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ConstantPool {
    /// Pool strings (Java `constants`).
    pub constants: Vec<String>,
}

impl ConstantPool {
    /// Constructs an empty pool (Java `()` constructor).
    #[must_use]
    pub fn new(constants: Vec<String>) -> Self {
        Self { constants }
    }

    /// Replaces the pool strings (Java `setNew`).
    pub fn set_constants(&mut self, constants: Vec<String>) {
        self.constants = constants;
    }

    /// Whether the pool is empty (Java `isEmpty()`).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.constants.is_empty()
    }

    /// Java `toString()` form (`"x " + constants`, the
    /// Java list rendering `[a, b]`).
    #[must_use]
    pub fn java_to_string(&self) -> String {
        format!("x [{}]", self.constants.join(", "))
    }
}

impl std::fmt::Display for ConstantPool {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.java_to_string())
    }
}
