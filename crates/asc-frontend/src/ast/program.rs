//! Program, package, and type nodes.

use super::stmt::Stmt;
use crate::lexer::Span;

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
    pub name: Option<String>,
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

/// `import a.b.C;`. Mirrors `ImportDirectiveNode` + `ImportNode`.
#[derive(Clone, Debug, PartialEq)]
pub struct Import {
    pub path: String,
    pub span: Span,
    /// Span of the last `.` separator in `path` (`None` for undotted
    /// paths). The reference reports a broken dotted import at the
    /// separator (`…(25): col: 24 … import org.flexunit.assertThat;` with
    /// the caret under the dot); this span carries that column.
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
