// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `ABCVersion.java`
//! (flash/abc/ABCVersion.java:21-111).
//!
//! Upstream quirk preserved: Java `equals` returns
//! `true` for every same-class instance
//! (ABCVersion.java:103-110), so `PartialEq` here is
//! constant-true and intentionally inconsistent
//! with `compare_to`.

/// ABC version (Java `ABCVersion`).
#[derive(Debug, Clone, Copy)]
pub struct AbcVersion {
    /// Major version (Java `major`, default 46).
    pub major: i32,
    /// Minor version (Java `minor`, default 16).
    pub minor: i32,
}

impl Default for AbcVersion {
    fn default() -> Self {
        Self {
            major: 46,
            minor: 16,
        }
    }
}

impl AbcVersion {
    /// Constructs a version (Java constructor).
    #[must_use]
    pub const fn new(major: i32, minor: i32) -> Self {
        Self { major, minor }
    }

    /// Java `compareTo` (major diff, then minor diff).
    #[must_use]
    pub fn compare_to(&self, other: &Self) -> i32 {
        if self.major != other.major {
            return self.major - other.major;
        }
        self.minor - other.minor
    }

    /// Java `hashCode` (ABCVersion.java:94-100).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        let mut hash = 7_i32;
        hash = 53_i32.wrapping_mul(hash).wrapping_add(self.major);
        hash = 53_i32.wrapping_mul(hash).wrapping_add(self.minor);
        hash
    }
}

impl PartialEq for AbcVersion {
    /// Java `equals` (always true for same class;
    /// module doc).
    fn eq(&self, _other: &Self) -> bool {
        true
    }
}

impl Eq for AbcVersion {}

impl std::fmt::Display for AbcVersion {
    /// Java `toString` (`"major.minor"`).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}", self.major, self.minor)
    }
}
