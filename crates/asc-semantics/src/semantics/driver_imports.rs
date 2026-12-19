//! Semantics: import resolution checks for the resolver driver
//! (`resolveImportStatements` shape, `As3Compiler.java:611-616`).

use super::core::{ImportUse, Resolver, is_external};
use super::deps::{DefinitionCatalog, normalize_qname};
use super::symbols::{Diagnostic, Severity};
use super::util::{package_has, position_trailer};
use asc_parser::diag::AscCode;
use flex_ids::QName;

impl Resolver {
    pub(crate) fn check_import(
        &mut self,
        import: &ImportUse,
        catalog: Option<&dyn DefinitionCatalog>,
    ) {
        // Closed world (`resolveImportStatements` against the loaded
        // SWC/source tables, `As3Compiler.java:611-616`): with a
        // catalog present, external-prefix imports must still resolve
        // — `import flash.bogus.*;` errors `Definition flash.bogus
        // could not be found.` in the reference. Without a catalog the
        // resolver cannot prove absence, so external prefixes stay
        // lenient (per-unit isolation).
        let ok = if catalog.is_some() {
            self.import_resolvable(&import.path, import.wildcard, catalog, false)
        } else {
            self.import_ok(&import.path, import.wildcard, catalog)
        };
        if !ok {
            // Dotted imports carry the separator position for the
            // reference `(line): col:` block; undotted ones keep the
            // position-free shape.
            let message = match import.dot {
                Some(dot) => {
                    format!(
                        "unresolved import `{}`{}",
                        import.path,
                        position_trailer(&dot)
                    )
                }
                None => format!("unresolved import `{}`", import.path),
            };
            self.diagnostics.push(Diagnostic {
                path: self.files[import.file].clone(),
                message,
                span: import.span,
                severity: Severity::Error,
                code: AscCode::UnresolvedImport,
            });
        }
    }

    /// Shared import-resolvability test for use resolution: external
    /// prefixes always resolve (a broken explicit import still binds
    /// its name, so uses do not cascade — the reference logs the
    /// import error once); explicit paths need a known package item
    /// (local tables or the shared catalog); wildcards need a known
    /// package (local tables or the catalog's package index);
    /// top-level `import Foo;` is accepted as dynamic.
    pub(crate) fn import_ok(
        &self,
        path: &str,
        wildcard: bool,
        catalog: Option<&dyn DefinitionCatalog>,
    ) -> bool {
        self.import_resolvable(path, wildcard, catalog, true)
    }

    /// [`Self::import_ok`] core; `external_shortcut` keeps the
    /// external-prefix leniency for use resolution, while the
    /// closed-world import check passes `false` when a catalog is
    /// present so packages/definitions must actually exist.
    fn import_resolvable(
        &self,
        path: &str,
        wildcard: bool,
        catalog: Option<&dyn DefinitionCatalog>,
        external_shortcut: bool,
    ) -> bool {
        if external_shortcut && is_external(path) {
            return true;
        }
        if wildcard {
            let package = path.trim_end_matches(".*");
            self.packages.contains_key(package) || catalog.is_some_and(|c| c.has_package(package))
        } else if let Some(qname) = QName::try_parse_dotted(path) {
            self.packages
                .get(qname.package().as_str())
                .is_some_and(|p| package_has(p, qname.local().as_str()))
                || catalog.is_some_and(|c| c.has_definition(&normalize_qname(path)))
        } else {
            // `import Foo;` — a top-level name; accept (dynamic).
            true
        }
    }
}
