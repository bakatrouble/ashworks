//! `AscAdapter` construction/configuration helpers (split from `mod.rs`
//! for the layout cap).

use super::AscAdapter;

impl AscAdapter {
    #[must_use]
    pub fn new() -> Self {
        AscAdapter::default()
    }

    /// Set `-strict` (undefined-call errors) for the resolver pass.
    #[must_use]
    pub fn with_strict(mut self, strict: bool) -> Self {
        self.strict = strict;
        self
    }

    /// Set `CONFIG::name` define values for parsing.
    #[must_use]
    pub fn with_defines(mut self, defines: Vec<(String, String)>) -> Self {
        self.defines = defines;
        self
    }

    /// Attach the compile source path for same-package sibling lookup
    /// (`CompilerAPI.hasDefinition` over `SourcePath`).
    #[must_use]
    pub fn with_source_path(mut self, source_path: ash_resolve::SourcePath) -> Self {
        self.source_path = Some(source_path);
        self
    }

    /// Expression deps the reference never records: bare SWC package functions.
    /// Java's `transferDependencies` moves only runtime-unresolved refs
    /// into `unit.expressions`; a resolved free-function call (imported
    /// or playerglobal) enters no dependency set, so the dep and its
    /// `ext` entry must not be harvested. Class-valued expression deps
    /// are unaffected.
    pub(super) fn is_package_function_dep(
        &self,
        dep: &ash_asc_semantics::semantics::Dependency,
        symbols: &ash_resolve::SymbolTable,
    ) -> bool {
        dep.kind == ash_asc_semantics::semantics::DepKind::Expression
            && self.abc.is_package_function(symbols, &dep.qname)
    }
}
