//! `NsQualifiedName`: the explicit typed form of the AS3
//! namespace-qualified written form `ns::name` (design section 2:
//! special forms are explicit, not string conventions).
//!
//! This is deliberately separate from [`crate::QName`], which
//! models package qualification only (`a.b:C` / `a.b.C`).
//! [`crate::QName::parse_any`] keeps `ns::name` text whole as a
//! bare local name (matching the pre-S0 string helpers); use
//! [`NsQualifiedName::parse`] to split qualifier from name.

use crate::symbol::Symbol;
use std::fmt;

/// A namespace-qualified name `ns::name`: qualifier plus local
/// name. This is the typed form of the AS3 `ns::name` written
/// form (also `"uri"::name`, whose qualifier keeps its quotes);
/// it is deliberately separate from [`QName`], which models
/// package qualification only.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct NsQualifiedName {
    /// Qualifier left of `::`, verbatim.
    pub qualifier: Symbol,
    /// Name right of `::`.
    pub name: Symbol,
}

impl NsQualifiedName {
    /// Split `ns::name` at the first `::`. `None` when there is no
    /// `::`, or either side is empty.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let (qualifier, name) = text.split_once("::")?;
        if qualifier.is_empty() || name.is_empty() {
            return None;
        }
        Some(Self {
            qualifier: Symbol::intern(qualifier),
            name: Symbol::intern(name),
        })
    }
}

impl fmt::Display for NsQualifiedName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}::{}", self.qualifier.as_str(), self.name.as_str())
    }
}

impl fmt::Debug for NsQualifiedName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NsQualifiedName")
            .field("qualifier", &self.qualifier.as_str())
            .field("name", &self.name.as_str())
            .finish()
    }
}
