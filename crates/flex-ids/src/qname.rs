//! `PackageName`, `QName`, and `NsQualifiedName`: the one definition
//! of a qualified name (design `docs/workflow/design-ids-visitor-facts.md`
//! section 2).
//!
//! The canonical in-memory form is `(package, name)` with the package
//! a dotted path (`"mx.controls"`, `""` for the unnamed package).
//! Dotted (`a.b.C`) and colon (`a.b:C`) renderings are derived views;
//! the colon form exists only for Java-visible artifacts (catalogs,
//! link reports) whose format is unchanged.
//!
//! Special forms are handled explicitly, mirroring Java
//! `NameFormatter` (`NameFormatter.java:92-111` toColon,
//! `:124-128` retrievePackageName, `:181-187` toQName):
//!
//! - **Vector specializations** (`__AS3__.vec.Vector`, `Vector$int`,
//!   `Vector.<T>`): the dotted and colon prefixes are recognized
//!   *before* the generic last-separator split, so the applied form
//!   `__AS3__.vec.Vector.<int>` parses to package `__AS3__.vec` and
//!   local `Vector.<int>` — never to package `__AS3__.vec.Vector`
//!   (the generic split's wrong answer). The local part is an
//!   ordinary interned string here; typed type arguments belong to
//!   the later `TypeRef` step, not to `QName`.
//! - **Namespace-qualified names** (`ns::name`): not package QNames
//!   at all. [`QName::parse_any`] keeps them as bare local names
//!   (matching the previous `split_dotted` helpers, which also kept
//!   the whole `ns::name` text in the local slot); [`crate::NsQualifiedName`]
//!   is the explicit typed form that splits qualifier from name.
//! - **Leading-dot names** (`.C`): the dot at index 0 is not a
//!   separator for [`QName::parse_any`] (Java toColon guards `i > 0`,
//!   `NameFormatter.java:107`), so `.C` round-trips as `".C"`.
//!   [`QName::parse_dotted`] follows toQName instead and splits it
//!   to `("", "C")`. Both behaviors are pinned by tests with this
//!   rationale; real definition ids are never leading-dot names.

use crate::symbol::Symbol;
use std::borrow::Cow;
use std::fmt;

/// Package of every `Vector` specialization (`StandardDefs.java:106`
/// `PACKAGE___AS3___VEC`).
pub const VECTOR_PACKAGE: &str = "__AS3__.vec";
/// Dotted spelling of the generic vector class
/// (`StandardDefs.CLASS_VECTOR`, `NameFormatter.java:96-99`).
pub const VECTOR_DOTTED: &str = "__AS3__.vec.Vector";
/// Colon spelling (`SymbolTable.VECTOR`, `NameFormatter.java:100-103`).
pub const VECTOR_COLON: &str = "__AS3__.vec:Vector";

/// A dotted package path, interned as one [`Symbol`]
/// (`""` is the unnamed package).
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct PackageName(Symbol);

impl PackageName {
    /// Intern a dotted package path (`"mx.controls"` or `""`).
    #[must_use]
    pub fn intern(package: &str) -> Self {
        Self(Symbol::intern(package))
    }

    /// The unnamed package (`""`).
    #[must_use]
    pub fn unnamed() -> Self {
        Self(Symbol::empty())
    }

    /// The backing symbol.
    #[must_use]
    pub const fn as_symbol(self) -> Symbol {
        self.0
    }

    /// The dotted path content (`""` when unnamed).
    #[must_use]
    pub fn as_str(self) -> &'static str {
        self.0.as_str()
    }

    /// Whether this is the unnamed package.
    #[must_use]
    pub fn is_unnamed(self) -> bool {
        self.0.is_empty()
    }

    /// `true` when `prefix` is this package or a whole-segment
    /// ancestor of it (`"mx"` prefixes `"mx.controls"`, but not
    /// `"mxcontrols"`).
    #[must_use]
    pub fn starts_with_package_prefix(self, prefix: &Self) -> bool {
        let (here, there) = (self.as_str(), prefix.as_str());
        if there.is_empty() {
            return true;
        }
        match here.strip_prefix(there) {
            Some("") => true,
            Some(rest) => rest.starts_with('.'),
            None => false,
        }
    }

    /// String-prefix variant of
    /// [`Self::starts_with_package_prefix`]: a trailing `.` or `:`
    /// on `prefix` is ignored (the `EXTERNAL_PREFIXES` table mixes
    /// `flash.` and `mx:` spellings), then the check is
    /// segment-aware.
    #[must_use]
    pub fn starts_with_package_str(self, prefix: &str) -> bool {
        let trimmed = prefix.trim_end_matches(['.', ':']);
        self.starts_with_package_prefix(&Self::intern(trimmed))
    }

    /// Non-empty `.`-separated segments, in order.
    pub fn segments(self) -> impl Iterator<Item = &'static str> {
        self.as_str().split('.').filter(|s| !s.is_empty())
    }

    /// Java `normalizePackageName` (`NameFormatter.java:133-136`):
    /// strip a trailing `$internal` suffix from the package text.
    #[must_use]
    pub fn without_internal_suffix(self) -> Self {
        match self.as_str().strip_suffix("$internal") {
            Some(head) => Self::intern(head),
            None => self,
        }
    }
}

impl fmt::Display for PackageName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl fmt::Debug for PackageName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("PackageName").field(&self.as_str()).finish()
    }
}

impl PartialOrd for PackageName {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for PackageName {
    /// Lexicographic by dotted content (via [`Symbol`]'s `Ord`).
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.0.cmp(&other.0)
    }
}

/// A package-qualified definition name: `(package, local)`.
/// Canonical form is the dotted package plus the local name, e.g.
/// `mx.controls` + `Button`.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct QName {
    /// Defining package (`""` for the unnamed package).
    pub package: PackageName,
    /// Local (unqualified) name, e.g. `Button`, `Vector$int`,
    /// `Vector.<int>`.
    pub name: Symbol,
}

impl QName {
    /// Build from typed parts.
    #[must_use]
    pub const fn new(package: PackageName, name: Symbol) -> Self {
        Self { package, name }
    }

    /// Build from raw strings (interns both parts).
    #[must_use]
    pub fn from_parts(package: &str, name: &str) -> Self {
        Self::new(PackageName::intern(package), Symbol::intern(name))
    }

    /// The generic `Vector` class (`__AS3__.vec.Vector`).
    #[must_use]
    pub fn vector() -> Self {
        Self::from_parts(VECTOR_PACKAGE, "Vector")
    }

    /// Defining package. (Field and method share the briefed name;
    /// both spellings are the same value.)
    #[must_use]
    pub const fn package(&self) -> PackageName {
        self.package
    }

    /// Local name (the [`Symbol`] in [`Self::name`]).
    #[must_use]
    pub const fn local(&self) -> Symbol {
        self.name
    }

    /// Whether this name is in `package` (exact package equality;
    /// unnamed matches unnamed).
    #[must_use]
    pub fn is_in_package(&self, package: &PackageName) -> bool {
        self.package == *package
    }

    /// Whether this name's package is `prefix` or lives under it
    /// (segment-aware; see [`PackageName::starts_with_package_prefix`]).
    #[must_use]
    pub fn starts_with_package_prefix(&self, prefix: &PackageName) -> bool {
        self.package.starts_with_package_prefix(prefix)
    }

    /// Whether this is a `Vector` specialization: package
    /// `__AS3__.vec` and a local starting with `Vector` (`Vector`,
    /// `Vector$int`, `Vector.<T>`). Mirrors Java's `startsWith`
    /// prefix test (`NameFormatter.java:96-103`) with no
    /// segment-boundary check, exactly like the reference.
    #[must_use]
    pub fn is_vector(&self) -> bool {
        self.package.as_str() == VECTOR_PACKAGE && self.name.as_str().starts_with("Vector")
    }

    /// Dotted rendering (`a.b.C`; bare local when unnamed).
    #[must_use]
    pub const fn dotted(&self) -> DottedDisplay {
        DottedDisplay(*self)
    }

    /// Colon rendering (`a.b:C`; bare local when unnamed). For
    /// Java-visible artifacts only — the in-memory form stays
    /// `(package, name)`.
    #[must_use]
    pub const fn colon(&self) -> ColonDisplay {
        ColonDisplay(*self)
    }

    /// Parse a dotted-form name (`a.b.C`). Colons are first
    /// normalized to dots (Java `toDot`, `NameFormatter.java:83-86`,
    /// as `retrievePackageName` does), so colon input also parses;
    /// [`Self::parse_any`] is the entry point that preserves
    /// namespace-qualified `ns::name` text instead. Splits at the
    /// last `.` including index 0 (`.C` → `("", "C")`, Java
    /// `toQName` `:181-187`); the vector prefixes are recognized
    /// before the split either way.
    #[must_use]
    pub fn parse_dotted(text: &str) -> Self {
        if let Some(qname) = parse_vector(text) {
            return qname;
        }
        let dotted: Cow<'_, str> = if text.contains(':') {
            Cow::Owned(text.replace(':', "."))
        } else {
            Cow::Borrowed(text)
        };
        match dotted.rfind('.') {
            Some(i) => Self::from_parts(&dotted[..i], &dotted[i + 1..]),
            None => Self::from_parts("", &dotted),
        }
    }

    /// [`Self::parse_dotted`] for inputs that must contain a `.`
    /// separator: `None` iff the (colon-normalized) text has no
    /// `.`. This is the `asc-semantics` `split_dotted` port
    /// (`semantics/core.rs`, pre-S0), whose callers skip bare names.
    #[must_use]
    pub fn try_parse_dotted(text: &str) -> Option<Self> {
        let normalized: Cow<'_, str> = if text.contains(':') {
            Cow::Owned(text.replace(':', "."))
        } else {
            Cow::Borrowed(text)
        };
        normalized
            .contains('.')
            .then(|| Self::parse_dotted(&normalized))
    }

    /// Parse a colon-form name (`a.b:C`): splits at the last `:`
    /// (the `split_qname` colon branch). Lenient by design: input
    /// without a colon falls back to dotted parsing, and the vector
    /// prefixes parse in either spelling. Prefer
    /// [`Self::parse_any`] when the input form is unknown.
    #[must_use]
    pub fn parse_colon(text: &str) -> Self {
        if let Some(qname) = parse_vector(text) {
            return qname;
        }
        if text.contains("::") {
            return Self::from_parts("", text);
        }
        match text.rfind(':') {
            Some(i) => Self::from_parts(&text[..i], &text[i + 1..]),
            None => Self::parse_dotted(text),
        }
    }

    /// Parse either form, idempotently: `parse_any` of the dotted
    /// or colon rendering of any parsed name returns the same
    /// `QName`, and re-parsing a rendering is stable. Resolution
    /// order: vector prefixes; `ns::name` kept whole as a bare
    /// local (see module docs); last `:` when any colon is present
    /// (the old `split_qname` branch); otherwise the last `.` at an
    /// index `> 0`. Mixed forms like `a:b.C` are not valid
    /// definition ids — they resolve by the last-colon rule and no
    /// caller feeds them.
    #[must_use]
    pub fn parse_any(text: &str) -> Self {
        if let Some(qname) = parse_vector(text) {
            return qname;
        }
        if text.contains("::") {
            return Self::from_parts("", text);
        }
        if let Some(i) = text.rfind(':') {
            return Self::from_parts(&text[..i], &text[i + 1..]);
        }
        match text.rfind('.') {
            Some(i) if i > 0 => Self::from_parts(&text[..i], &text[i + 1..]),
            _ => Self::from_parts("", text),
        }
    }
}

impl fmt::Display for QName {
    /// The dotted form (same as [`QName::dotted`]).
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.dotted().fmt(f)
    }
}

impl fmt::Debug for QName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("QName")
            .field("package", &self.package.as_str())
            .field("name", &self.name.as_str())
            .finish()
    }
}

/// Vector-prefix arm shared by all parsers (module docs).
fn parse_vector(text: &str) -> Option<QName> {
    for prefix in [VECTOR_DOTTED, VECTOR_COLON] {
        if let Some(rest) = text.strip_prefix(prefix) {
            let local = format!("Vector{rest}");
            return Some(QName::from_parts(VECTOR_PACKAGE, &local));
        }
    }
    None
}

/// Dotted rendering of a [`QName`] (`a.b.C`).
#[derive(Clone, Copy)]
pub struct DottedDisplay(pub QName);

impl fmt::Display for DottedDisplay {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let qname = self.0;
        if qname.package.is_unnamed() {
            f.write_str(qname.name.as_str())
        } else {
            write!(f, "{}.{}", qname.package.as_str(), qname.name.as_str())
        }
    }
}

/// Colon rendering of a [`QName`] (`a.b:C`).
#[derive(Clone, Copy)]
pub struct ColonDisplay(pub QName);

impl fmt::Display for ColonDisplay {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let qname = self.0;
        if qname.package.is_unnamed() {
            f.write_str(qname.name.as_str())
        } else {
            write!(f, "{}:{}", qname.package.as_str(), qname.name.as_str())
        }
    }
}
