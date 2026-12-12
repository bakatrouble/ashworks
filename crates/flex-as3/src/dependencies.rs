//! Per-use dependency kinds (`i`/`n`/`s`/`e`).
//!
//! Java counterparts: `flex2.compiler.swc.SwcDependencySet`
//! (`INHERITANCE`/`NAMESPACE`/`SIGNATURE`/`EXPRESSION`) and the four
//! `CompilationUnit` sets they persist (`inheritance`, `namespaces`,
//! `types`, `expressions`).
//!
//! Mapping used here (and by the `asc-frontend` resolver, whose codes
//! round-trip through [`DependencyKind::from_code`]):
//!
//! - `Inheritance` (`i`): `extends` / `implements` targets — the only
//!   prerequisite edges (the linker's catalog `i`-deps).
//! - `Namespace` (`n`): `ns::` qualifiers (`unit.namespaces`).
//! - `Signature` (`s`): type positions — annotations, `as`/`is`,
//!   member/param/return types (`unit.types`).
//! - `Expression` (`e`): value positions — loads, calls, embeds, style
//!   type refs (`unit.expressions`).
//!
//! [`program_dependencies`] computes the per-unit list over the lowered
//! mini AST: only actually-referenced QNames, never wildcard specs or
//! unused imports (the wildcard over-approximation the adapter path
//! replaces).

use super::ast::Program;

/// Dependency kind. Codes match `SwcDependencySet` exactly.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DependencyKind {
    Inheritance,
    Namespace,
    Signature,
    Expression,
}

impl DependencyKind {
    /// Catalog `type` code (`i`/`n`/`s`/`e`).
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            DependencyKind::Inheritance => "i",
            DependencyKind::Namespace => "n",
            DependencyKind::Signature => "s",
            DependencyKind::Expression => "e",
        }
    }

    /// Inverse of [`DependencyKind::code`].
    #[must_use]
    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "i" => Some(DependencyKind::Inheritance),
            "n" => Some(DependencyKind::Namespace),
            "s" => Some(DependencyKind::Signature),
            "e" => Some(DependencyKind::Expression),
            _ => None,
        }
    }

    /// Owning `CompilationUnit` set name (for diagnostics).
    #[must_use]
    pub fn java_set(self) -> &'static str {
        match self {
            DependencyKind::Inheritance => "inheritance",
            DependencyKind::Namespace => "namespaces",
            DependencyKind::Signature => "types",
            DependencyKind::Expression => "expressions",
        }
    }
}

/// One actually-referenced definition (dotted QName + kind).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Dependency {
    pub qname: String,
    pub kind: DependencyKind,
}

impl Dependency {
    pub fn new(qname: impl Into<String>, kind: DependencyKind) -> Self {
        Self {
            qname: qname.into(),
            kind,
        }
    }

    /// `true` for import specs (`a.b.*`, `a.b:*`, bare `*`) — never a
    /// per-use dependency.
    #[must_use]
    pub fn is_wildcard(&self) -> bool {
        is_wildcard_spec(&self.qname)
    }
}

/// `true` for wildcard import specs (`a.b.*`, `a:b:*`, bare `*`).
#[must_use]
pub fn is_wildcard_spec(qname: &str) -> bool {
    qname.ends_with(".*") || qname.ends_with(":*") || qname == "*"
}

/// Top-level player globals needing no link (subset consulted by
/// [`program_dependencies`]; full resolution lives in `asc-frontend`).
#[must_use]
pub fn is_builtin(name: &str) -> bool {
    matches!(
        name,
        "*" | "void"
            | "String"
            | "int"
            | "uint"
            | "Number"
            | "Boolean"
            | "Array"
            | "Object"
            | "Function"
            | "Class"
            | "RegExp"
            | "XML"
            | "XMLList"
            | "Namespace"
            | "QName"
            | "Date"
            | "Error"
            | "Math"
    )
}

/// Dotted normal form (`:` → `.`).
#[must_use]
pub fn normalize(qname: &str) -> String {
    qname.replace(':', ".")
}

/// Deduplicate by QName, first kind wins, order-preserving.
#[must_use]
pub fn dedup(deps: Vec<Dependency>) -> Vec<Dependency> {
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::with_capacity(deps.len());
    for dep in deps {
        // Per-category membership (`Dependency` hashes on both fields):
        // the same name in two categories stays two entries.
        if seen.insert(dep.clone()) {
            out.push(dep);
        }
    }
    out
}

/// QName strings of a dependency list, in order.
#[must_use]
pub fn qnames(deps: &[Dependency]) -> Vec<String> {
    deps.iter().map(|d| d.qname.clone()).collect()
}

/// Qualify a possibly-bare name through explicit imports: dotted names
/// pass through; bare names resolve against the last segment of an
/// explicit (non-wildcard) import; anything else is `None` (local,
/// builtin, or genuinely unresolvable — never a dependency).
fn qualify(name: &str, imports: &[String]) -> Option<String> {
    let name = name.trim();
    if name.is_empty() || name == "*" || name == "void" || is_builtin(name) {
        return None;
    }
    if name.contains('.') || name.contains(':') {
        let dotted = normalize(name);
        return (!is_wildcard_spec(&dotted)).then_some(dotted);
    }
    imports
        .iter()
        .filter(|import| !is_wildcard_spec(import))
        .find(|import| import.rsplit(['.', ':']).next() == Some(name))
        .map(|import| normalize(import))
}

/// Per-use dependencies over a lowered program: superclass/interfaces as
/// inheritance, member types as signature, each only when actually
/// referenced (wildcard specs and unused imports contribute nothing).
/// Bodies are opaque in the mini AST, so value-position (`e`) names come
/// from the `asc-frontend` resolver instead — this covers the declarative
/// (`i`/`s`) half with the same codes.
#[must_use]
pub fn program_dependencies(program: &Program) -> Vec<Dependency> {
    let mut out = Vec::new();
    for class in &program.classes {
        if let Some(base) = class.super_class.as_deref()
            && let Some(qname) = qualify(base, &class.imports)
        {
            out.push(Dependency::new(qname, DependencyKind::Inheritance));
        }
        for iface in &class.interfaces {
            if let Some(qname) = qualify(iface, &class.imports) {
                out.push(Dependency::new(qname, DependencyKind::Inheritance));
            }
        }
        for member in &class.members {
            let ty = match member {
                super::ast::Member::Var(v) => Some(v.ty.as_str()),
                super::ast::Member::Getter(g) => Some(g.ty.as_str()),
                super::ast::Member::Setter(s) => Some(s.ty.as_str()),
                super::ast::Member::Method(_) => None,
            };
            if let Some(ty) = ty
                && let Some(qname) = qualify(ty, &class.imports)
            {
                out.push(Dependency::new(qname, DependencyKind::Signature));
            }
        }
    }
    dedup(out)
}
