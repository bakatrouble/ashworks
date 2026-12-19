//! Import-resolution facts for the lowering (FLEX-330, Rascal-comparison
//! R5 slice 1).
//!
//! The resolver already records every `import` statement it collects
//! ([`super::super::semantics`] `ImportUse`); this module publishes
//! them as typed facts so the emitter can consume the resolution
//! instead of re-scanning the AST (`abc-emit`'s `imports_scan`).
//! Kind classification mirrors the emitter's: a wildcard names its
//! package, an explicit import names its local short name, a bare
//! (undotted) import names the top-level definition directly.

use asc_parser::ast::ImportPath;
use asc_parser::lexer::Span;
use serde::Serialize;

use crate::semantics::Resolver;
use crate::semantics::symbols::ScopeKind;

/// Lexical site of one import statement, as the emitter's import
/// consumers see it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub enum ImportContext {
    /// Outside any `package` block (a statement of the program).
    OutsidePackage,
    /// A `package` item; the payload is the package uri (`""` for the
    /// default package).
    Package(String),
    /// A direct member of a class body; the payload is the class's
    /// dotted name. These join only that class's scope, innermost
    /// first (the emitter drops them into the class scope at class
    /// emission, never into the script scope).
    ClassBody(String),
    /// Recorded during collection at a site no emitter import scan
    /// reaches (function bodies and the like). Published for
    /// completeness; the emitter ignores these.
    Other,
}

/// Shape of one import path.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum ImportFactKind {
    /// `import pkg.*;` — [`ImportFact::path`] is the package.
    Wildcard,
    /// `import pkg.Name;` — [`ImportFact::local`] is `Name`.
    Explicit,
    /// `import Name;` — [`ImportFact::path`] is the bare name.
    Bare,
}

/// One `import` statement in the unit, in collection order
/// (packages before outside-package statements, mirroring the
/// resolver walk — consumers group by [`ImportFact::context`]).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ImportFact {
    /// Source path passed to `add_source`.
    pub file: String,
    /// Dotted target path as written; for wildcards the package only
    /// (no `.*` suffix), matching the emitter's wildcard table.
    pub path: String,
    pub kind: ImportFactKind,
    /// Local short name for explicit imports (`None` otherwise).
    pub local: Option<String>,
    pub context: ImportContext,
    pub span: Span,
}

impl Resolver {
    /// Import facts for every source added so far, in collection
    /// order. Pure projection of the recorded import uses: no
    /// resolution outcome (broken imports stay listed; the emitter's
    /// tables are syntactic, not validity-gated).
    #[must_use]
    pub(crate) fn import_facts(&self) -> Vec<ImportFact> {
        self.imports
            .iter()
            .map(|use_| {
                let (kind, path, local) = match use_.path {
                    ImportPath::Wildcard(package) => {
                        (ImportFactKind::Wildcard, package.as_str().to_string(), None)
                    }
                    ImportPath::Named(qname) if qname.package.is_unnamed() => {
                        (ImportFactKind::Bare, use_.path.to_string(), None)
                    }
                    ImportPath::Named(qname) => (
                        ImportFactKind::Explicit,
                        use_.path.to_string(),
                        Some(qname.local().as_str().to_string()),
                    ),
                };
                let context = match &use_.class_body {
                    Some(dotted) => ImportContext::ClassBody(dotted.clone()),
                    None => match self.scopes[use_.scope.0].kind {
                        ScopeKind::Package => ImportContext::Package(
                            self.scopes[use_.scope.0]
                                .package
                                .clone()
                                .unwrap_or_default(),
                        ),
                        ScopeKind::File => ImportContext::OutsidePackage,
                        _ => ImportContext::Other,
                    },
                };
                ImportFact {
                    file: self.files[use_.file].clone(),
                    path,
                    kind,
                    local,
                    context,
                    span: use_.span,
                }
            })
            .collect()
    }
}
