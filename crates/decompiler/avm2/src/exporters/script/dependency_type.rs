// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `DependencyType.java`.

use std::fmt;

/// Why a dependency was recorded (Java
/// `DependencyType`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DependencyType {
    /// Superclass/interface (Java `INHERITANCE`).
    Inheritance,
    /// Namespace reference (Java `NAMESPACE`).
    Namespace,
    /// Type signature (Java `SIGNATURE`).
    Signature,
    /// Expression use (Java `EXPRESSION`).
    Expression,
}

impl fmt::Display for DependencyType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Inheritance => "INHERITANCE",
            Self::Namespace => "NAMESPACE",
            Self::Signature => "SIGNATURE",
            Self::Expression => "EXPRESSION",
        })
    }
}
