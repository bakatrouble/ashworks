//! Program, package, and type nodes.

use super::stmt::Stmt;
use crate::as3::span::Span;
use ash_ids::{NodeId, PackageName, QName, Symbol};

/// A whole compilation unit. Mirrors `ProgramNode`. `id` is the
/// per-file node id assigned by the post-parse numbering pass
/// (equality and `Debug` ignore it, like [`super::Expr`]).
#[derive(Clone)]
pub struct Program {
    pub id: NodeId,
    pub packages: Vec<Package>,
    /// Top-level statements for script-style units (no `package` wrapper).
    pub statements: Vec<Stmt>,
    pub span: Span,
}

impl PartialEq for Program {
    fn eq(&self, other: &Self) -> bool {
        self.packages == other.packages
            && self.statements == other.statements
            && self.span == other.span
    }
}

#[expect(
    clippy::missing_fields_in_debug,
    reason = "id is node identity, not content (mirrors PartialEq)"
)]
impl std::fmt::Debug for Program {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Program")
            .field("packages", &self.packages)
            .field("statements", &self.statements)
            .field("span", &self.span)
            .finish()
    }
}

/// `package [name] { … }`. Mirrors `PackageDefinitionNode` (+`PackageNameNode`).
/// `id` mirrors [`Program::id`].
#[derive(Clone)]
pub struct Package {
    pub id: NodeId,
    pub name: Option<Symbol>,
    pub items: Vec<PackageItem>,
    pub span: Span,
}

impl PartialEq for Package {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name && self.items == other.items && self.span == other.span
    }
}

#[expect(
    clippy::missing_fields_in_debug,
    reason = "id is node identity, not content (mirrors PartialEq)"
)]
impl std::fmt::Debug for Package {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Package")
            .field("name", &self.name)
            .field("items", &self.items)
            .field("span", &self.span)
            .finish()
    }
}

/// Anything that may appear directly inside a `package { … }` block.
#[derive(Clone, Debug, PartialEq)]
pub enum PackageItem {
    Import(Import),
    // Boxed: statements are ~200 bytes, imports ~48 (`large_enum_variant`).
    Stmt(Box<Stmt>),
}

/// Structured form of an `import` path: one named definition
/// (`a.b.C`, resolved [`QName`]) or a package wildcard (`a.b.*`).
/// Display reproduces the historical dotted text (`a.b.C` / `a.b.*`)
/// diagnostics and dependency tables print.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ImportPath {
    /// `import a.b.C;` (package `a.b`, name `C`; unnamed package for
    /// `import C;`).
    Named(QName),
    /// `import a.b.*;` (package `a.b`; unnamed for `import.*;`).
    Wildcard(PackageName),
}

impl ImportPath {
    /// Parse the dotted text form (`a.b.C` / `a.b.*`); the boundary
    /// constructor for synthesized imports and string tables.
    #[must_use]
    pub fn parse(text: &str) -> Self {
        match text.strip_suffix(".*") {
            Some(pkg) => Self::Wildcard(PackageName::intern(pkg)),
            None => Self::Named(QName::parse_dotted(text)),
        }
    }

    /// Build from written identifier segments (parser output):
    /// a trailing `*` segment over a nonempty prefix is a wildcard,
    /// anything else is a named path (a lone `*` stays the named
    /// top-level name `*`, as written).
    #[must_use]
    pub fn from_segments(segments: &[Symbol]) -> Self {
        let mut iter = segments.iter();
        let Some(first) = iter.next() else {
            return Self::Named(QName::from_parts("", ""));
        };
        let mut package = first.as_str().to_string();
        let mut last = *first;
        for seg in iter {
            last = *seg;
            if !package.is_empty() {
                package.push('.');
            }
            package.push_str(seg.as_str());
        }
        if last.as_str() == "*" && segments.len() > 1 {
            let pkg = package.strip_suffix(".*").unwrap_or(&package).to_string();
            Self::Wildcard(PackageName::intern(&pkg))
        } else {
            let pkg = match package.rfind('.') {
                Some(i) => &package[..i],
                None => "",
            };
            Self::Named(QName::from_parts(pkg, last.as_str()))
        }
    }

    #[must_use]
    pub fn is_wildcard(&self) -> bool {
        matches!(self, Self::Wildcard(_))
    }

    /// `true` for a bare top-level import (`import C;`).
    #[must_use]
    pub fn is_bare(&self) -> bool {
        matches!(self, Self::Named(q) if q.package.is_unnamed())
    }

    /// Imported package (the wildcard package, or the named
    /// definition's package; unnamed for bare imports).
    #[must_use]
    pub const fn package(&self) -> PackageName {
        match self {
            Self::Named(qname) => qname.package,
            Self::Wildcard(package) => *package,
        }
    }

    #[must_use]
    pub const fn wildcard_package(&self) -> Option<PackageName> {
        match self {
            Self::Wildcard(package) => Some(*package),
            Self::Named(_) => None,
        }
    }

    #[must_use]
    pub const fn named(&self) -> Option<QName> {
        match self {
            Self::Named(qname) => Some(*qname),
            Self::Wildcard(_) => None,
        }
    }

    /// Imported definition name; `None` for wildcards.
    #[must_use]
    pub const fn name(&self) -> Option<Symbol> {
        match self {
            Self::Named(qname) => Some(qname.name),
            Self::Wildcard(_) => None,
        }
    }
}

impl std::fmt::Display for ImportPath {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Named(qname) => qname.dotted().fmt(f),
            Self::Wildcard(package) => write!(f, "{package}.*"),
        }
    }
}

/// `import a.b.C;`. Mirrors `ImportDirectiveNode` + `ImportNode`.
/// `id` mirrors [`Program::id`].
#[derive(Clone)]
pub struct Import {
    pub id: NodeId,
    pub path: ImportPath,
    pub span: Span,
    /// Span of the last `.` separator in `path` (`None` for undotted
    /// paths). The reference reports a broken dotted import at the
    /// separator (with the caret under the dot); this span carries that
    /// column.
    pub last_dot: Option<Span>,
}

impl PartialEq for Import {
    fn eq(&self, other: &Self) -> bool {
        self.path == other.path && self.span == other.span && self.last_dot == other.last_dot
    }
}

#[expect(
    clippy::missing_fields_in_debug,
    reason = "id is node identity, not content (mirrors PartialEq)"
)]
impl std::fmt::Debug for Import {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Import")
            .field("path", &self.path)
            .field("span", &self.span)
            .field("last_dot", &self.last_dot)
            .finish()
    }
}

impl Program {
    /// Spanless hand-built root (zero span, unnumbered) for
    /// synthesized compilation units.
    #[must_use]
    pub fn new(packages: Vec<Package>, statements: Vec<Stmt>) -> Self {
        Self {
            id: super::UNNUMBERED_NODE,
            packages,
            statements,
            span: Span::ZERO,
        }
    }

    /// Empty spanless unit (payload-only / placeholder trees).
    #[must_use]
    pub fn empty() -> Self {
        Self::new(Vec::new(), Vec::new())
    }
}

impl Package {
    /// Spanless hand-built package (zero span, unnumbered).
    #[must_use]
    pub fn new(name: Option<Symbol>, items: Vec<PackageItem>) -> Self {
        Self {
            id: super::UNNUMBERED_NODE,
            name,
            items,
            span: Span::ZERO,
        }
    }
}

impl Import {
    /// Spanless synthesized import (zero span, unnumbered, no
    /// dot-separator span).
    #[must_use]
    pub fn new(path: ImportPath) -> Self {
        Self {
            id: super::UNNUMBERED_NODE,
            path,
            span: Span::ZERO,
            last_dot: None,
        }
    }
}
