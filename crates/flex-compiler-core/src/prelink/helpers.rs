//! Small prelink source-provider helpers.

use crate::{CompilationUnit, Source, SymbolTable};

/// Whether a QName is already provided by a staged source or symbol.
#[must_use]
pub(super) fn already_have(sources: &[Source], symbols: &SymbolTable, qname: &str) -> bool {
    let want = qname.replace(':', ".");
    sources.iter().any(|source| {
        source
            .name
            .replace('\\', "/")
            .replace('/', ".")
            .contains(want.as_str())
    }) || symbols.lookup(qname).is_some()
}

/// Symbols provided by units that already carry generated companion
/// classes, so the dependency pull won't stage their original MXML.
#[must_use]
pub(super) fn provided_symbols(units: &[CompilationUnit]) -> SymbolTable {
    let mut symbols = SymbolTable::default();
    for unit in units {
        if let Some(names) = unit.context.get("mxml.extra_units") {
            for name in names.split(',') {
                let generated = format!("{name}-generated.as");
                symbols.define(name, &generated);
            }
        }
    }
    symbols
}
