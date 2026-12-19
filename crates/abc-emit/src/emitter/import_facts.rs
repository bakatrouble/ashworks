//! Facts-driven import tables (FLEX-330, R5 imports slice).
//!
//! When the driver supplies the semantics lowering's import facts
//! (see [`super::Emitter::set_import_facts`]), the package/script
//! import tables and the class-body import merge build from those
//! facts instead of re-scanning the AST (`imports_scan`). The scan
//! remains the fallback for facts-less callers (generated units
//! emitted without a semantics run). Table arithmetic (outside-
//! package imports first in the absorb case, first-wins explicit
//! entries, dedup-preserved wildcard order, class-body wildcards
//! ahead of the script's) is identical in both paths; the dual-run
//! tests in `tests/unit/emitter_import_facts.rs` pin byte equality.

use super::imports_scan::explicit_short;
use super::namespaces::qualify_pkg;
use asc_parser::ast as A;
use asc_semantics::typed::{ImportContext, ImportFact, ImportFactKind};
use std::collections::{HashMap, HashSet};

/// Import tables for one script scope, as built by
/// [`Emitter::emit_script`] callers: explicit short name → dotted
/// path, bare import names, wildcard packages in order, and the
/// last package-import line (the `$init` trailing debug flush).
pub(super) type ImportTables = (
    HashMap<String, String>,
    HashSet<String>,
    Vec<String>,
    Option<u32>,
);

impl super::Emitter<'_> {
    /// Supply the import facts of the *next* single-program
    /// emission (the program passed to the following
    /// [`Emitter::emit_program_with`]): the semantics lowering's
    /// `imports` for exactly that program. Consumed once; clearing
    /// happens even on emission error. Multi-file indexed emission
    /// (`index_program` + `emit_indexed` used directly) never
    /// activates facts and keeps the AST scan.
    pub fn set_import_facts(&mut self, facts: Vec<ImportFact>) {
        self.import_facts = Some(facts);
    }

    /// Facts of the given context group (`Package(uri)` /
    /// `OutsidePackage`), cloned in collection order; `None` when
    /// no facts drive this emission.
    fn facts_group(&self, pick: impl Fn(&ImportContext) -> bool) -> Option<Vec<ImportFact>> {
        let facts = self.active_import_facts.as_ref()?;
        Some(facts.iter().filter(|f| pick(&f.context)).cloned().collect())
    }

    /// Import tables for package `uri` (outside-package facts
    /// first, then the package's own — the absorb-case scan order),
    /// plus the emitted items (package statements, then the
    /// absorbed outside statements). Falls back to the AST scan
    /// when no facts drive this emission.
    pub(super) fn package_import_tables(
        &self,
        uri: &str,
        extra_stmts: &[A::Stmt],
        pkg: &A::Package,
    ) -> (ImportTables, Vec<A::Stmt>) {
        if let Some(outside) = self.facts_group(|c| matches!(c, ImportContext::OutsidePackage))
            && let Some(own) =
                self.facts_group(|c| matches!(c, ImportContext::Package(p) if p == uri))
        {
            let (mut explicit, mut bare, mut wildcards) =
                (HashMap::new(), HashSet::new(), Vec::new());
            for fact in outside.iter().chain(&own) {
                apply_fact(&mut explicit, &mut bare, &mut wildcards, fact);
            }
            let last_import_line = own.last().map(|f| f.span.line);
            let mut items: Vec<A::Stmt> = pkg
                .items
                .iter()
                .filter_map(|item| match item {
                    A::PackageItem::Stmt(s) => Some((**s).clone()),
                    A::PackageItem::Import(_) => None,
                })
                .collect();
            items.extend(extra_stmts.iter().cloned());
            return ((explicit, bare, wildcards, last_import_line), items);
        }
        scan_package_imports(extra_stmts, pkg)
    }

    /// Import tables for the statements-only script (outside-package
    /// facts, or the AST scan). The scan path reports no
    /// last-import line (the script scan in `emit_script` derives
    /// it from the emitted items, as before).
    pub(super) fn statements_import_tables(&self, stmts: &[A::Stmt]) -> ImportTables {
        if let Some(outside) = self.facts_group(|c| matches!(c, ImportContext::OutsidePackage)) {
            let (mut explicit, mut bare, mut wildcards) =
                (HashMap::new(), HashSet::new(), Vec::new());
            for fact in &outside {
                apply_fact(&mut explicit, &mut bare, &mut wildcards, fact);
            }
            let last = outside.last().map(|f| f.span.line);
            return (explicit, bare, wildcards, last);
        }
        (
            super::imports_scan::explicit_imports(stmts),
            super::imports_scan::bare_imports(stmts),
            super::imports_scan::wildcard_imports(stmts),
            None,
        )
    }

    /// Class-body import facts for `c` (direct members only, as
    /// recorded), or `None` when no facts drive this emission.
    fn class_body_facts(&self, c: &A::ClassDef) -> Option<Vec<ImportFact>> {
        let dotted = qualify_pkg(&self.imports.package, &c.name.to_string());
        self.facts_group(|ctx| matches!(ctx, ImportContext::ClassBody(d) if *d == dotted))
    }

    /// Merge `c`'s class-body import facts into the active scope
    /// (the facts arm of `merge_class_member_imports`): explicit
    /// imports overwrite package-level ones, class wildcards lead
    /// the merged wildcard list — the scan's arithmetic verbatim.
    pub(super) fn merge_class_member_import_facts(&mut self, c: &A::ClassDef) {
        let Some(facts) = self.class_body_facts(c) else {
            return;
        };
        let mut wildcards: Vec<String> = Vec::new();
        for fact in &facts {
            match fact.kind {
                ImportFactKind::Wildcard => {
                    if !wildcards.contains(&fact.path) {
                        wildcards.push(fact.path.clone());
                    }
                }
                ImportFactKind::Explicit => {
                    if let Some(local) = &fact.local {
                        self.imports
                            .explicit
                            .insert(local.clone(), fact.path.clone());
                    }
                }
                ImportFactKind::Bare => {
                    self.imports.bare_imports.insert(fact.path.clone());
                }
            }
        }
        if wildcards.is_empty() {
            return;
        }
        let mut merged = wildcards;
        for p in &self.imports.wildcard_packages {
            if !merged.contains(p) {
                merged.push(p.clone());
            }
        }
        self.imports.wildcard_packages = merged;
    }

    /// Explicit short names from `c`'s class-body import facts (the
    /// facts arm of `class_ref_names`' member scan), or `None` when
    /// no facts drive this emission.
    pub(super) fn class_body_explicit_fact_names(&self, c: &A::ClassDef) -> Option<Vec<String>> {
        let facts = self.class_body_facts(c)?;
        Some(
            facts
                .iter()
                .filter(|f| f.kind == ImportFactKind::Explicit)
                .filter_map(|f| f.local.clone())
                .collect(),
        )
    }
}

/// One fact into the package tables (outside/package scan
/// arithmetic: explicit first-wins, wildcard dedup-preserved).
fn apply_fact(
    explicit: &mut HashMap<String, String>,
    bare: &mut HashSet<String>,
    wildcards: &mut Vec<String>,
    fact: &ImportFact,
) {
    match fact.kind {
        ImportFactKind::Wildcard => {
            if !wildcards.contains(&fact.path) {
                wildcards.push(fact.path.clone());
            }
        }
        ImportFactKind::Explicit => {
            if let Some(local) = &fact.local {
                explicit
                    .entry(local.clone())
                    .or_insert_with(|| fact.path.clone());
            }
        }
        ImportFactKind::Bare => {
            bare.insert(fact.path.clone());
        }
    }
}

/// The AST-scan package tables (fallback when no facts drive the
/// emission): outside-`package` imports textually follow the block
/// but scan innermost-first so they win name collisions; the last
/// package-import line rides along for the `$init` trailing flush.
fn scan_package_imports(extra_stmts: &[A::Stmt], pkg: &A::Package) -> (ImportTables, Vec<A::Stmt>) {
    let mut items: Vec<A::Stmt> = Vec::new();
    let mut explicit = HashMap::new();
    let mut bare: HashSet<String> = HashSet::new();
    let mut wildcards: Vec<String> = Vec::new();
    let mut last_import_line: Option<u32> = None;
    for stmt in extra_stmts {
        let A::StmtKind::Import(import) = &stmt.kind else {
            continue;
        };
        if let Some(wpkg) = import.path.wildcard_package() {
            if !wildcards.iter().any(|p| p == wpkg.as_str()) {
                wildcards.push(wpkg.as_str().to_string());
            }
        } else if let Some(last) = explicit_short(import.path) {
            explicit
                .entry(last)
                .or_insert_with(|| import.path.to_string());
        } else {
            bare.insert(import.path.to_string());
        }
    }
    for item in &pkg.items {
        match item {
            A::PackageItem::Import(import) => {
                last_import_line = Some(import.span.line);
                if let Some(wpkg) = import.path.wildcard_package() {
                    if !wildcards.iter().any(|p| p == wpkg.as_str()) {
                        wildcards.push(wpkg.as_str().to_string());
                    }
                } else if let Some(last) = explicit_short(import.path) {
                    explicit
                        .entry(last)
                        .or_insert_with(|| import.path.to_string());
                } else {
                    bare.insert(import.path.to_string());
                }
            }
            A::PackageItem::Stmt(s) => items.push((**s).clone()),
        }
    }
    items.extend(extra_stmts.iter().cloned());
    ((explicit, bare, wildcards, last_import_line), items)
}
