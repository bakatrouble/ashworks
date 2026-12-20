//! Small prelink source-provider helpers.

use std::collections::HashSet;

use flex_resolve::{CompilationUnit, GeneratedKind, Source, SymbolTable};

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
    }) || symbols.lookup_str(qname).is_some()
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
                symbols.define_str(name, &generated);
            }
        }
    }
    symbols
}

/// Fixed-point growth key (`_Styles` headers / FlexInit calls).
pub(super) fn generated_growth_key(kind: GeneratedKind, code: &str) -> HashSet<String> {
    if kind == GeneratedKind::Styles {
        style_blocks(code)
    } else {
        code.lines()
            .map(str::trim)
            .filter_map(|line| line.strip_suffix(".enableAccessibility();"))
            .map(str::to_string)
            .collect()
    }
}

fn style_blocks(code: &str) -> HashSet<String> {
    code.lines()
        .map(str::trim_start)
        .filter_map(|line| line.strip_prefix("// "))
        .filter(|header| !header.contains("://"))
        .map(str::to_string)
        .collect()
}
