// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `Dependency.java`.

use std::fmt;

use crate::flash::exporters::script::dependency_type::DependencyType;
use crate::graph::dotted_chain::DottedChain;

/// One recorded dependency (Java `Dependency`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dependency {
    id: DottedChain,
    dep_type: DependencyType,
}

impl Dependency {
    /// Constructs a dependency (Java ctor).
    #[must_use]
    pub const fn new(id: DottedChain, dep_type: DependencyType) -> Self {
        Self { id, dep_type }
    }

    /// Dependency id chain (Java `getId`).
    #[must_use]
    pub fn id(&self) -> &DottedChain {
        &self.id
    }

    /// Dependency kind (Java `getType`).
    #[must_use]
    pub const fn dep_type(&self) -> DependencyType {
        self.dep_type
    }
}

impl fmt::Display for Dependency {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ({})", self.id.to_raw_string(), self.dep_type)
    }
}
