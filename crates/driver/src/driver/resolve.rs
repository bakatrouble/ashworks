//! Driver resolve phases: `resolveInheritance`, `resolveNamespace`,
//! `resolveType` (+ strict `resolveImportStatements`).
//!
//! Per-phase decomposition — Java work vs where the port does it:
//!
//! * `resolveInheritance` (`CompilerAPI.java:3127-3175`): register every
//!   unit's top-level definitions in the symbol table (Java: the parse1
//!   wrapper, `CompilerAPI.java:2884`; port: here, called after each
//!   unit's parse1 in batch2 `:463` and after the parse1 sweep in
//!   batch1 `:278`), then promote each unresolved MultiName in
//!   `unit.inheritance` via `resolveMultiName` (`:3155`), record the
//!   tail source (`:3159`), add the vertex/edge to igraph+dgraph
//!   (`:3161-3162`), file the history (`:3164`), and swap MultiName for
//!   QName (`:3165-3172`). Port: adapters record the MultiNames at
//!   parse1 (ASC: the `InheritanceEvaluator` analogue,
//!   `As3Compiler.java:418-424`); the promoted QName joins
//!   `unit.deps` with kind `i`, which is how the port keeps
//!   igraph/dgraph membership (linker + PreLink wave replay read the
//!   kind codes).
//! * `resolveNamespace` (`CompilerAPI.java:3177-3225`): identical shape
//!   over `unit.namespaces`, dgraph-only edge (`:3212`). Port: ASC analyze1 records the MultiNames (`As3Compiler.java:544` transfer); kind `n`.
//! * `resolveType` (`CompilerAPI.java:3561-3660`): `types` loop (`:3582-3607`), then namespaces retry (`:3633-3658`); port idempotence comes from MultiName removal + history.
//!   Port: ASC analyze2 records types+namespaces (`As3Compiler.java:606-608`); kind `s`, then `n` again. Strict mode
//!   then runs `resolveImportStatements` (`CompilerAPI.java:3669-3708`,
//!   call gates `:329-332` / `:508-511`): prune import packages / definitions with no source-path or SWC answer. Port visibility is
//!   the merged `SymbolCatalog` over the symbol table (SWC seeds + unit
//!   definitions), so an unstaged source-path package prunes here even
//!   though Java would keep it — the pruned lists are diagnostic state
//!   only (their Java consumer is ASC's analyze3 verify,
//!   `As3Compiler.java:665-669`, which the port's resolver performs at
//!   analyze time), so nothing observable follows from the difference.
//! * `resolveMultiName` (`CompilerAPI.java:3878-3960`): cache hit
//!   (`:3882-3889`), per-candidate `findSourceByQName` (`:3896`),
//!   ambiguity → null (`:3936-3951`), `registerMultiName` +
//!   `registerQName` (`:3955-3956`). The `findDefinition` pull
//!   (`:3899-3914`, via `:3230-3276`: sourceList → sourcePath →
//!   resources → SWC, appending the found source) has no driver seam in the port — `CompileConfig` carries no source path — and stays
//!   where the port already pulls: PreLink `discover_missing_sources`
//!   (`resolve/sources.rs:210`, driven from `prelink/mod.rs:281`) plus
//!   CLI staging hints. Ambiguity is recorded in
//!   `UnitResolveState.ambiguous` and the MultiName stays unresolved (Java logs `AmbiguousMultiname` and returns null, `:3938-3951`);
//!   the port does not double-report or abort, because the adapter
//!   harvest already resolved the name innermost-first against the verified catalog (`asc-frontend` `deps.rs:277-288`).
//!
//! Non-ASC adapters (MXML/CSS/FXG) record already-qualified QName
//! dependencies during parse1/analyze (the port's model collection
//! resolves against the manifest/SWC catalog directly, where Java's
//! MXML parse1 transfers DocumentInfo MultiNames,
//! `InterfaceCompiler.java:284`), so their resolve sets stay empty and these phases are correct no-ops for their units.

use ash_asc_semantics::semantics::DefinitionCatalog as _;

use crate::resolve::SymbolCatalog;
use crate::{CompilationUnit, Driver, MultiName, Source, SymbolTable};
use ash_ids::{DepKinds, QName, Symbol};

/// Record one promoted QName dependency with its category kind.
fn record_dep(unit: &mut CompilationUnit, qname: QName, kind: DepKinds) {
    unit.deps.add_kinded(qname, kind);
}

/// Outcome of one `resolveMultiName` promotion
/// (`CompilerAPI.java:3878-3960`).
enum MultiNameResolution {
    /// The QName the MultiName promoted to.
    Resolved(QName),
    /// No candidate namespace named a known definition.
    Unresolved,
    /// Two distinct candidate QNames claimed the name
    /// (`AmbiguousMultiname`, `CompilerAPI.java:3936-3951`).
    Ambiguous(QName, QName),
}

/// `CompilerAPI.resolveMultiName` (`CompilerAPI.java:3878-3960`):
/// promote a MultiName (candidate namespace URIs + local part) to a
/// QName against the symbol table, caching the result.
fn resolve_multi_name(
    multi_name: &MultiName,
    symbol_table: &mut SymbolTable,
) -> MultiNameResolution {
    // `symbolTable.isMultiNameResolved(multiName)` cache hit (:3882-3889).
    if let Some(qname) = symbol_table.is_multi_name_resolved(multi_name) {
        return MultiNameResolution::Resolved(qname);
    }
    let mut found: Option<(QName, Symbol)> = None;
    for namespace_uri in &multi_name.namespaces {
        // `symbolTable.findSourceByQName(namespaceURI[j], localPart)` (:3896).
        // The `findDefinition` fallback pull (:3899-3914) lives in the
        // port's PreLink/staging layer (see module docs).
        let qname = multi_name.candidate_qname(*namespace_uri);
        let Some(source) = symbol_table.find_source_by_qname(&qname) else {
            continue;
        };
        match &found {
            None => found = Some((qname, source)),
            // A second distinct QName is ambiguous (:3926-3932): Java
            // logs `AmbiguousMultiname` and returns null (:3936-3951).
            Some((first, _)) if *first != qname => {
                return MultiNameResolution::Ambiguous(*first, qname);
            }
            Some(_) => {}
        }
    }
    match found {
        Some((qname, source)) => {
            // `symbolTable.registerMultiName(multiName, qName)` +
            // `registerQName(qName, source)` (:3955-3956).
            symbol_table.register_multi_name(multi_name, &qname);
            symbol_table.register_qname(&qname, source.as_str());
            MultiNameResolution::Resolved(qname)
        }
        None => MultiNameResolution::Unresolved,
    }
}

impl Driver<'_> {
    /// `CompilerAPI.resolveInheritance`: register top-level definitions,
    /// then promote each unit's unresolved inheritance MultiNames to
    /// QName dependency edges (range citations in the body below).
    /// Registers/promotes over every unit (serial semantics).
    pub(super) fn resolve_inheritance(
        &mut self,
        _sources: &[Source],
        units: &mut [CompilationUnit],
        symbols: &mut SymbolTable,
    ) {
        self.resolve_inheritance_committed(units, symbols, &|_| true);
    }

    /// Scoped `resolveInheritance` (slice 11): only units
    /// satisfying `committed` register/promote (two-phase
    /// replay passes the `Parse1`-bit predicate, slice 13).
    /// Serial path: scoped ≡ stock (uncommitted units have
    /// empty definitions).
    pub(super) fn resolve_inheritance_scoped(
        &mut self,
        units: &mut [CompilationUnit],
        symbols: &mut SymbolTable,
        committed: &dyn Fn(&CompilationUnit) -> bool,
    ) {
        self.resolve_inheritance_committed(units, symbols, committed);
    }

    fn resolve_inheritance_committed(
        &mut self,
        units: &mut [CompilationUnit],
        symbols: &mut SymbolTable,
        committed: &dyn Fn(&CompilationUnit) -> bool,
    ) {
        // `symbolTable.registerQNames(u.topLevelDefinitions, ...)`
        // (`CompilerAPI.java:2884`, in the parse1 wrapper).
        for (idx, unit) in units.iter().enumerate() {
            if !committed(unit) {
                continue;
            }
            // Slice 14: register only definitions appended
            // since this unit's last registration in this batch
            // (append-only parse1 writes; first-wins define()).
            if idx >= self.registered_defs.len() {
                self.registered_defs.resize(idx + 1, 0);
            }
            let definitions: Vec<QName> = unit.defs.definitions().collect();
            let start = self.registered_defs[idx].min(definitions.len());
            for definition in &definitions[start..] {
                symbols.define(definition, &unit.source_name);
            }
            self.registered_defs[idx] = definitions.len();
        }
        // Port provisioning (thin configs only): minimal stubs for the
        // generated factory's bare framework references; see
        // `ash_as3::adapters::asc::symbols` `seed_factory_stubs`.
        ash_as3::adapters::seed_factory_stubs(symbols);
        self.replay_promotions(units, symbols, |s| &s.inheritance_history, committed);
        for unit in units.iter_mut() {
            if !committed(unit) || unit.resolve_state.inheritance.is_empty() {
                continue;
            }
            let pending = std::mem::take(&mut unit.resolve_state.inheritance);
            let mut remaining: Vec<MultiName> = Vec::new();
            let mut qnames: Vec<QName> = Vec::new();
            for multi_name in &pending {
                match resolve_multi_name(multi_name, symbols) {
                    MultiNameResolution::Resolved(qname) => {
                        // `tailSource = symbolTable.findSourceByQName(qName)`;
                        // `addVertexToGraphs(...)` + `addEdgeToGraphs(igraph,
                        // dgraph, ...)` (:3159-3162). The port's edge is the
                        // kinded dependency recorded below.
                        unit.resolve_state
                            .inheritance_history
                            .push((multi_name.clone(), qname));
                        qnames.push(qname);
                    }
                    MultiNameResolution::Ambiguous(first, second) => {
                        unit.resolve_state
                            .ambiguous
                            .push((multi_name.clone(), first, second));
                        remaining.push(multi_name.clone());
                    }
                    MultiNameResolution::Unresolved => remaining.push(multi_name.clone()),
                }
            }
            unit.resolve_state.inheritance = remaining;
            // `u.inheritance.addAll(qNames)` after removing the
            // MultiNames (:3165-3172); kind `i` keeps igraph membership.
            for qname in qnames {
                record_dep(unit, qname, DepKinds::INHERITANCE);
            }
        }
        symbols.publish_snapshot();
        self.mark("resolveInheritance");
    }

    /// `CompilerAPI.resolveNamespace`: promote each unit's unresolved
    /// namespace MultiNames (use-namespace directives and `ns::`
    /// qualifiers) after analyze1 (range citations in the body below).
    pub(super) fn resolve_namespace(
        &mut self,
        units: &mut [CompilationUnit],
        symbols: &mut SymbolTable,
    ) {
        self.replay_promotions(units, symbols, |s| &s.namespace_history, &|_| true);
        for unit in units.iter_mut() {
            if unit.resolve_state.namespaces.is_empty() {
                continue;
            }
            let pending = std::mem::take(&mut unit.resolve_state.namespaces);
            let mut remaining: Vec<MultiName> = Vec::new();
            let mut qnames: Vec<QName> = Vec::new();
            for multi_name in &pending {
                match resolve_multi_name(multi_name, symbols) {
                    MultiNameResolution::Resolved(qname) => {
                        // Tail source + dgraph-only edge (:3209-3212).
                        unit.resolve_state
                            .namespace_history
                            .push((multi_name.clone(), qname));
                        qnames.push(qname);
                    }
                    MultiNameResolution::Ambiguous(first, second) => {
                        unit.resolve_state
                            .ambiguous
                            .push((multi_name.clone(), first, second));
                        remaining.push(multi_name.clone());
                    }
                    MultiNameResolution::Unresolved => remaining.push(multi_name.clone()),
                }
            }
            unit.resolve_state.namespaces = remaining;
            // `u.namespaces.addAll(qNames)` (:3214-3222); kind `n`.
            for qname in qnames {
                record_dep(unit, qname, DepKinds::NAMESPACE);
            }
        }
        symbols.publish_snapshot();
        self.mark("resolveNamespace");
    }

    /// `CompilerAPI.resolveType`: promote type MultiNames, then retry
    /// namespace MultiNames, after analyze2 (range citations below).
    pub(super) fn resolve_type(
        &mut self,
        units: &mut [CompilationUnit],
        symbols: &mut SymbolTable,
    ) {
        self.replay_promotions(units, symbols, |s| &s.type_history, &|_| true);
        // First loop: `u.types` MultiNames (:3582-3607).
        for unit in units.iter_mut() {
            if unit.resolve_state.types.is_empty() {
                continue;
            }
            let pending = std::mem::take(&mut unit.resolve_state.types);
            let mut remaining: Vec<MultiName> = Vec::new();
            let mut qnames: Vec<QName> = Vec::new();
            for multi_name in &pending {
                match resolve_multi_name(multi_name, symbols) {
                    MultiNameResolution::Resolved(qname) => {
                        // Tail source + dgraph-only edge (:3593-3596).
                        unit.resolve_state
                            .type_history
                            .push((multi_name.clone(), qname));
                        qnames.push(qname);
                    }
                    MultiNameResolution::Ambiguous(first, second) => {
                        unit.resolve_state
                            .ambiguous
                            .push((multi_name.clone(), first, second));
                        remaining.push(multi_name.clone());
                    }
                    MultiNameResolution::Unresolved => remaining.push(multi_name.clone()),
                }
            }
            unit.resolve_state.types = remaining;
            // `u.types.addAll(qNames)` (:3598-3606); kind `s`.
            for qname in qnames {
                record_dep(unit, qname, DepKinds::SIGNATURE);
            }
        }
        // Second loop: namespace retry (:3610-3659). Java guards it with
        // the `resolveType` workflow bit (:3615-3621); the port's
        // removal + history above makes re-runs idempotent instead.
        for unit in units.iter_mut() {
            if unit.resolve_state.namespaces.is_empty() {
                continue;
            }
            let pending = std::mem::take(&mut unit.resolve_state.namespaces);
            let mut remaining: Vec<MultiName> = Vec::new();
            let mut qnames: Vec<QName> = Vec::new();
            for multi_name in &pending {
                match resolve_multi_name(multi_name, symbols) {
                    MultiNameResolution::Resolved(qname) => {
                        unit.resolve_state
                            .namespace_history
                            .push((multi_name.clone(), qname));
                        qnames.push(qname);
                    }
                    MultiNameResolution::Ambiguous(first, second) => {
                        unit.resolve_state
                            .ambiguous
                            .push((multi_name.clone(), first, second));
                        remaining.push(multi_name.clone());
                    }
                    MultiNameResolution::Unresolved => remaining.push(multi_name.clone()),
                }
            }
            unit.resolve_state.namespaces = remaining;
            for qname in qnames {
                record_dep(unit, qname, DepKinds::NAMESPACE);
            }
        }
        // Strict-only import prune (call gates `CompilerAPI.java:329-332`
        // and `:508-511`).
        if self.config.strict {
            self.resolve_import_statements(units, symbols);
        }
        symbols.publish_snapshot();
        self.mark("resolveType");
    }

    /// `CompilerAPI.resolveExpression`: promote value-position
    /// MultiNames recorded at analyze2 (`As3Compiler.java:611`
    /// `rt_unresolved` transfer). Java removes every MultiName from
    /// the set whether or not it resolved — the unresolved residue
    /// carries false positives (`CompilerAPI.java:3768-3778`) — and
    /// records resolved QNames as expression (kind `e`) deps
    /// (`:3740-3783`). Sites: batch1 gated `strict || warnings`
    /// (`:335-340`) + unconditional post-postprocess (`:379`); batch2
    /// analyze2/generate/postprocess unconditional (`:513-518,:559,:577`).
    pub(super) fn resolve_expressions(
        &mut self,
        units: &mut [CompilationUnit],
        symbols: &mut SymbolTable,
    ) {
        self.replay_promotions(units, symbols, |s| &s.expression_history, &|_| true);
        for unit in units.iter_mut() {
            if unit.resolve_state.expressions.is_empty() {
                continue;
            }
            let pending = std::mem::take(&mut unit.resolve_state.expressions);
            let mut qnames: Vec<QName> = Vec::new();
            for multi_name in &pending {
                if let MultiNameResolution::Resolved(qname) =
                    resolve_multi_name(multi_name, symbols)
                {
                    unit.resolve_state
                        .expression_history
                        .push((multi_name.clone(), qname));
                    qnames.push(qname);
                }
            }
            // Unresolved/ambiguous MultiNames drop with the set
            // (Java `iterator.remove()` on every entry, :3775-3778).
            for qname in qnames {
                record_dep(unit, qname, DepKinds::EXPRESSION);
            }
        }
        symbols.publish_snapshot();
        self.mark("resolveExpression");
    }

    /// `CompilerAPI.resolveImportStatements`: drop recorded import packages /
    /// definitions the merged catalog cannot see (`hasPackage` `:3692`,
    /// `hasDefinition` `:3702` over source path + SWC; port:
    /// `SymbolCatalog` over the symbol table). Runs only under strict.
    pub(super) fn resolve_import_statements(
        &mut self,
        units: &mut [CompilationUnit],
        symbols: &mut SymbolTable,
    ) {
        let catalog = SymbolCatalog::new(symbols);
        for unit in units.iter_mut() {
            unit.resolve_state
                .import_packages
                .retain(|package| catalog.has_package(package.as_str()));
            unit.resolve_state
                .import_definitions
                .retain(|definition| catalog.has_definition(&definition.dotted().to_string()));
        }
        self.mark("resolveImportStatements");
    }
}
