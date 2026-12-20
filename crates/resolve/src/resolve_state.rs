//! Per-unit unresolved-name state.
//!
//! Mirrors the `CompilationUnit` dependency sets and histories
//! (`CompilationUnit.java:176-195`): `inheritance`, `namespaces`,
//! `types` hold still-unresolved `MultiName`s (candidate namespace
//! URIs plus a local part), and the matching `*History` maps record
//! each MultiName a resolve phase promoted to a QName. Sub-compiler
//! adapters populate the sets (the `As3Compiler` transfer points:
//! parse1 inheritance at `As3Compiler.java:418-424`, analyze1
//! namespaces at `:544`, analyze2 types/namespaces/imports at
//! `:606-616`); the driver's
//! `resolveInheritance`/`resolveNamespace`/`resolveType` phases
//! (`CompilerAPI.java:3127`, `:3177`, `:3561`) consume them.
//!
//! The merged, already-resolved dependency list stays on
//! the driver crate's `CompilationUnit::deps` (kind codes `i`/`n`/`s`/`e`);
//! these sets hold only what the resolve phases still own. A
//! resolved MultiName leaves its set and joins `deps` with its
//! category code, exactly as Java removes the MultiName and adds
//! the QName (`CompilerAPI.java:3163-3172`, `:3213-3222`,
//! `:3597-3606`). The `SymbolTable` itself lives in
//! `symbol_table.rs`.

use flex_ids::{QName, Symbol};
use serde::{Deserialize, Serialize};

/// An unresolved name: candidate namespace URIs plus the local part.
/// Mirrors `flex2.compiler.util.MultiName` (`namespaceURI[]` +
/// `localPart`), the form `CompilerAPI.resolveMultiName` consumes
/// (`CompilerAPI.java:3891-3892`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct MultiName {
    /// Candidate namespace URIs, in the order the producing pass
    /// recorded them (imports / wildcards / own package / global `""`).
    pub namespaces: Vec<Symbol>,
    /// The local part (`Widget` in `mx.controls.Widget`).
    pub local: Symbol,
}

impl MultiName {
    #[must_use]
    pub fn new(namespaces: Vec<Symbol>, local: Symbol) -> Self {
        MultiName { namespaces, local }
    }

    /// QName for one candidate namespace (`ns.local`, bare `local`
    /// for the global namespace) — Java's
    /// `QName(namespaceURI, localPart)` at
    /// `CompilerAPI.java:3920-3929`.
    #[must_use]
    pub fn candidate_qname(&self, namespace: Symbol) -> QName {
        QName::from_parts(namespace.as_str(), self.local.as_str())
    }
}

/// Java's per-category unresolved sets + resolution histories plus
/// the strict-mode import statements
/// (`CompilationUnit.java:176-195`, `:189-190`).
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct UnitResolveState {
    /// Unresolved `extends`/`implements` names (`unit.inheritance`).
    pub inheritance: Vec<MultiName>,
    /// Unresolved `use namespace` / `ns::` qualifier names
    /// (`unit.namespaces`).
    pub namespaces: Vec<MultiName>,
    /// Unresolved type-position names (`unit.types`).
    pub types: Vec<MultiName>,
    /// Unresolved value-position names (`unit.expressions`,
    /// `CompilationUnit.java:181-183`).
    pub expressions: Vec<MultiName>,
    /// MultiName → QName promotions, per category (`*History` maps).
    pub inheritance_history: Vec<(MultiName, QName)>,
    pub namespace_history: Vec<(MultiName, QName)>,
    pub type_history: Vec<(MultiName, QName)>,
    pub expression_history: Vec<(MultiName, QName)>,
    /// Wildcard-import packages awaiting the strict prune
    /// (`unit.importPackageStatements`, `CompilationUnit.java:189`).
    pub import_packages: Vec<Symbol>,
    /// Explicit-import definitions awaiting the strict prune
    /// (`unit.importDefinitionStatements`, `CompilationUnit.java:190`).
    pub import_definitions: Vec<QName>,
    /// MultiNames two distinct candidate QNames claimed
    /// (`AmbiguousMultiname`, `CompilerAPI.java:3936-3951`): kept
    /// unresolved in their category set, with both candidate QNames.
    pub ambiguous: Vec<(MultiName, QName, QName)>,
}

fn add_unique(set: &mut Vec<MultiName>, history: &[(MultiName, QName)], name: MultiName) {
    // `transferDependencies` skips a name its history already promoted
    // (`As3Compiler.java:1201-1204`) and sets dedup (`Set<Name>`).
    if history.iter().any(|(seen, _)| seen == &name) || set.contains(&name) {
        return;
    }
    set.push(name);
}

impl UnitResolveState {
    /// Record an unresolved inheritance name (parse1 transfer).
    pub fn add_inheritance(&mut self, name: MultiName) {
        add_unique(&mut self.inheritance, &self.inheritance_history, name);
    }

    /// Record an unresolved namespace name (analyze1/analyze2 transfer).
    pub fn add_namespace(&mut self, name: MultiName) {
        add_unique(&mut self.namespaces, &self.namespace_history, name);
    }

    /// Record an unresolved type name (analyze2 transfer).
    pub fn add_type(&mut self, name: MultiName) {
        add_unique(&mut self.types, &self.type_history, name);
    }

    /// Record an unresolved value-position name (analyze2 transfer of
    /// the runtime-unresolved set, `As3Compiler.java:611`).
    pub fn add_expression(&mut self, name: MultiName) {
        add_unique(&mut self.expressions, &self.expression_history, name);
    }

    /// Record a wildcard-import package once (strict transfer).
    pub fn add_import_package(&mut self, package: Symbol) {
        if !self.import_packages.contains(&package) {
            self.import_packages.push(package);
        }
    }

    /// Record an explicit-import definition once (strict transfer).
    pub fn add_import_definition(&mut self, qname: QName) {
        if !self.import_definitions.contains(&qname) {
            self.import_definitions.push(qname);
        }
    }
}
