//! Implements-entry ordinal signal for the script-init interface dance.
//!
//! The Java backend publishes the second and later entries of a
//! multi-`implements` declaration through the class-style script path,
//! while first/only entries keep the interface path. The abc emitter cannot
//! see sibling entries (one unit per interface), so the driver derives the
//! ordinal per interface and hands it to `EmitOptions` as
//! `implements_entry_ordinal: usize` (0 = first/only entry, 1+ = subsequent).

use std::collections::HashMap;

use asc_frontend::ast as A;
use flex_ids::{QName, Symbol};

use crate::CompilationUnit;

fn collect_stmt(stmt: &A::Stmt, out: &mut Vec<Symbol>) {
    if let A::StmtKind::Class(class) = &stmt.kind {
        for iface in &class.interfaces {
            let head = iface.head();
            out.push(QName::parse_any(&head).local());
        }
    }
}

/// Ordered interface short names implemented by classes in `program`.
#[must_use]
pub fn implements_interfaces(program: &A::Program) -> Vec<Symbol> {
    let mut out = Vec::new();
    for pkg in &program.packages {
        for item in &pkg.items {
            if let A::PackageItem::Stmt(stmt) = item {
                collect_stmt(stmt, &mut out);
            }
        }
    }
    for stmt in &program.statements {
        collect_stmt(stmt, &mut out);
    }
    out
}

/// Interface short name → ordinal for entries after the first. A first or
/// only entry has no map row and defaults to 0 on every consumer.
#[must_use]
pub fn implements_entry_ordinals(units: &[CompilationUnit]) -> HashMap<Symbol, usize> {
    let mut map: HashMap<Symbol, usize> = HashMap::new();
    for unit in units {
        for (ordinal, name) in unit.deps.implements.iter().enumerate().skip(1) {
            map.entry(*name)
                .and_modify(|current| *current = (*current).min(ordinal))
                .or_insert(ordinal);
        }
    }
    map
}

/// Fill each unit's `implements_entry_ordinal` from the compile-wide census.
pub fn fill_implements_entry_ordinals(units: &mut [CompilationUnit]) {
    let ordinals = implements_entry_ordinals(units);
    for unit in units.iter_mut() {
        unit.deps.implements_entry_ordinal = unit
            .defined_classes
            .iter()
            .find_map(|(_, short)| ordinals.get(&Symbol::intern(short)).copied())
            .unwrap_or(0);
    }
}
