//! Program, package, and type nodes.

use super::stmt::Stmt;
use crate::lexer::Span;
use flex_ids::{PackageName, QName, Symbol};

/// A whole compilation unit. Mirrors `ProgramNode`.
#[derive(Clone, Debug, PartialEq)]
pub struct Program {
    pub packages: Vec<Package>,
    /// Top-level statements for script-style units (no `package` wrapper).
    pub statements: Vec<Stmt>,
    pub span: Span,
}

/// `package [name] { … }`. Mirrors `PackageDefinitionNode` (+`PackageNameNode`).
#[derive(Clone, Debug, PartialEq)]
pub struct Package {
    pub name: Option<Symbol>,
    pub items: Vec<PackageItem>,
    pub span: Span,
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
    /// `import a.b.*;` (package `a.b`; unnamed for `import .*;`).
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
#[derive(Clone, Debug, PartialEq)]
pub struct Import {
    pub path: ImportPath,
    pub span: Span,
    /// Span of the last `.` separator in `path` (`None` for undotted
    /// paths). The reference reports a broken dotted import at the
    /// separator (with the caret under the dot); this span carries that
    /// column.
    pub last_dot: Option<Span>,
}

/// Attribute list (`public private static final override …`, plus user
/// namespace qualifiers like `ruffle` in `ruffle function f()`).
/// Mirrors `AttributeListNode`.
pub type Attrs = Vec<String>;

/// A type in type position. Mirrors `TypeExpressionNode` (which wraps the
/// parsed type; nullability mirrors its `nullable_annotation`).
///
/// The parser keeps types structural (`Vector.<Vector.<int>>` nests) and
/// prints the dotted/apply form with [`TypeExpression::qualified`].
#[derive(Clone, Debug, PartialEq)]
pub struct TypeExpression {
    /// Dotted name (`a.b.C`), `*`, or `void`.
    pub base: String,
    /// `.<…>` arguments (`Vector.<int>` → `args: [int]`).
    pub args: Vec<TypeExpression>,
    /// Trailing `?` (`String?`). Only parsed in annotation positions, never
    /// after `as`/`is`/`instanceof` (where `?` starts a ternary).
    pub nullable: bool,
    pub span: Span,
}

impl TypeExpression {
    /// A plain type with no arguments (`int`, `*`, `void`, …).
    pub fn simple(base: impl Into<String>, span: Span) -> Self {
        Self {
            base: base.into(),
            args: Vec::new(),
            nullable: false,
            span,
        }
    }

    /// `true` for the `*` (any) type.
    #[must_use]
    pub fn is_star(&self) -> bool {
        self.base == "*" && self.args.is_empty()
    }

    /// The dotted/apply print form (`Vector.<Vector.<int>>`).
    #[must_use]
    pub fn qualified(&self) -> String {
        if self.args.is_empty() {
            return self.base.clone();
        }
        let inner: Vec<String> = self.args.iter().map(TypeExpression::qualified).collect();
        format!("{}.<{}>", self.base, inner.join(", "))
    }
}
