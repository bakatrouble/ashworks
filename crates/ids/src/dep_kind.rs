//! Catalog dependency category codes (`DepKinds`): the per-name
//! category set a compiled unit records for each dependency
//! (Java `CompilationUnit` per-category sets `i`/`n`/`s`/`e`,
//! unioned into the deps set by `CULinkable`).

/// Category set for one dependency name. A name used in several
/// categories carries every code (bitflags union, mirroring the
/// old multi-char set strings such as `"es"`).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct DepKinds(u8);

impl DepKinds {
    /// No category recorded yet (`""` in the old string form).
    pub const NONE: Self = Self(0);
    /// Inheritance (`extends`/`implements`, catalog `i`).
    pub const INHERITANCE: Self = Self(1 << 0);
    /// Namespace qualifiers (`ns::`, catalog `n`).
    pub const NAMESPACE: Self = Self(1 << 1);
    /// Type positions (annotations, `as`/`is`/`instanceof`, catalog `s`).
    pub const SIGNATURE: Self = Self(1 << 2);
    /// Value positions (loads and calls, catalog `e`).
    pub const EXPRESSION: Self = Self(1 << 3);

    /// Parse a code string (`"i"`, `"es"`, …). Unknown characters
    /// are ignored: producers only ever pass catalog codes.
    #[must_use]
    pub fn from_codes(codes: &str) -> Self {
        let mut out = Self::NONE;
        for ch in codes.chars() {
            out = out.union(Self::from_code(ch));
        }
        out
    }

    /// One code character as a singleton set (`NONE` otherwise).
    #[must_use]
    pub const fn from_code(ch: char) -> Self {
        match ch {
            'i' => Self::INHERITANCE,
            'n' => Self::NAMESPACE,
            's' => Self::SIGNATURE,
            'e' => Self::EXPRESSION,
            _ => Self::NONE,
        }
    }

    /// Canonical code string in `i`/`n`/`s`/`e` order (the stored
    /// insertion order of the old strings carried no meaning).
    #[must_use]
    pub fn to_code_string(self) -> String {
        let mut out = String::new();
        if self.contains(Self::INHERITANCE) {
            out.push('i');
        }
        if self.contains(Self::NAMESPACE) {
            out.push('n');
        }
        if self.contains(Self::SIGNATURE) {
            out.push('s');
        }
        if self.contains(Self::EXPRESSION) {
            out.push('e');
        }
        out
    }

    /// Raw bits (persistence/hash input).
    #[must_use]
    pub const fn bits(self) -> u8 {
        self.0
    }

    /// Rebuild from raw bits (unknown bits dropped).
    #[must_use]
    pub const fn from_bits(bits: u8) -> Self {
        Self(bits & 0x0f)
    }

    /// Whether every flag in `other` is set.
    #[must_use]
    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }

    /// Whether no category is recorded.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    #[must_use]
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

impl std::ops::BitOr for DepKinds {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self {
        self.union(rhs)
    }
}

impl std::fmt::Debug for DepKinds {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("DepKinds")
            .field(&self.to_code_string())
            .finish()
    }
}

impl std::fmt::Display for DepKinds {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.to_code_string())
    }
}
