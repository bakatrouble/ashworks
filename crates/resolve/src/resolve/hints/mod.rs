//! Syntactic source-path pull hints: QName references in one ActionScript
//! source that may name sibling files.
//!
//! Java counterpart: the `SourceList`/`SourcePath` pull behind
//! `resolveInheritance` — the reference compiles `helpers/Util.as` for
//! `helpers.Util.run(…)` even though only the target was named, and
//! `nsA.as` for `use namespace nsA`. The driver only sees per-use
//! *resolved* QNames (wildcard specs never become deps, member chains
//! collapse to their head), so the staging layer needs the raw syntactic
//! references: explicit import specs, every strict prefix of every dotted
//! member chain, `new` targets, type bases, qualifier heads, and bare
//! UpperCamel names for same-package/wildcard probing. Unparseable text
//! yields no hints (the driver reports the real syntax error later).

mod control;
mod scan;

use scan::scan_program;

/// References one ActionScript source makes that may name sibling files.
#[derive(Debug, Default)]
pub struct SourceHints {
    /// Explicit dotted QNames (import specs, dotted-chain prefixes, `new`
    /// targets, type bases). Tried as-is against the source path.
    pub qnames: Vec<String>,
    /// Wildcard-imported packages (`import a.b.*` → `a.b`): bare names are
    /// probed against these.
    pub wildcard_packages: Vec<String>,
    /// Bare names that may name sibling types: UpperCamel idents, qualifier
    /// heads (any case: `nsA::x`), `use namespace` names. Probed as-is plus
    /// `{enclosing-package}.{name}` and each wildcard package.
    pub bare_names: Vec<String>,
    /// Packages declared in this file (probe context for bare names; the
    /// empty package never probes).
    pub packages: Vec<String>,
}

impl SourceHints {
    pub(crate) fn push_qname(&mut self, qname: String) {
        if !qname.is_empty() && !self.qnames.contains(&qname) {
            self.qnames.push(qname);
        }
    }

    pub(crate) fn push_package(&mut self, package: String) {
        if !package.is_empty() && !self.wildcard_packages.contains(&package) {
            self.wildcard_packages.push(package);
        }
    }

    pub(crate) fn push_bare(&mut self, name: &str) {
        if !name.is_empty() && !self.bare_names.iter().any(|n| n == name) {
            self.bare_names.push(name.to_string());
        }
    }
}

/// Syntactic pull hints for `text` (empty when it does not parse — the
/// driver reports the real syntax error on its own pass).
#[must_use]
pub fn as_source_hints(text: &str) -> SourceHints {
    let Ok(program) = ash_asc_parser::parser::parse(text) else {
        return SourceHints::default();
    };
    let mut hints = SourceHints::default();
    scan_program(&program, &mut hints);
    // Binding-precise bare names: locals, params, imports, builtins, and
    // same-file declarations bind, so only genuinely external names probe
    // as files (a bound `H1` never names a sibling; an unbound one may).
    // `""` labels the hints-only pass (no diagnostics are read off it).
    let mut resolver = ash_asc_semantics::semantics::Resolver::new();
    resolver.add_source("", &program);
    for name in resolver.unbound_bare_names() {
        hints.push_bare(&name);
    }
    hints
}
