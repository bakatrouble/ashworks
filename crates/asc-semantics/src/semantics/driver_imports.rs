//! Semantics: import resolution checks for the resolver driver
//! (`resolveImportStatements` shape, `As3Compiler.java:611-616`).

use super::core::Resolver;
use super::deps::{DefinitionCatalog, normalize_qname};
use super::import_use::ImportUse;
use super::symbols::{Diagnostic, Severity};
use super::util::{is_external_path, package_has, position_trailer};
use ash_asc_parser::ast::ImportPath;
use ash_asc_parser::diag::AscCode;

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
            self.import_resolvable(import.path, catalog, false)
        } else {
            self.import_ok(import.path, catalog)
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
        path: ImportPath,
        catalog: Option<&dyn DefinitionCatalog>,
    ) -> bool {
        self.import_resolvable(path, catalog, true)
    }

    /// [`Self::import_ok`] core; `external_shortcut` keeps the
    /// external-prefix leniency for use resolution, while the
    /// closed-world import check passes `false` when a catalog is
    /// present so packages/definitions must actually exist.
    fn import_resolvable(
        &self,
        path: ImportPath,
        catalog: Option<&dyn DefinitionCatalog>,
        external_shortcut: bool,
    ) -> bool {
        if external_shortcut && is_external_path(path) {
            return true;
        }
        match path {
            ImportPath::Wildcard(package) => {
                self.packages.contains_key(package.as_str())
                    || catalog.is_some_and(|c| c.has_package(package.as_str()))
            }
            ImportPath::Named(qname) if !qname.package.is_unnamed() => {
                self.packages
                    .get(qname.package().as_str())
                    .is_some_and(|p| package_has(p, qname.local().as_str()))
                    || catalog
                        .is_some_and(|c| c.has_definition(&normalize_qname(&path.to_string())))
            }
            // `import Foo;` — a top-level name; accept (dynamic).
            ImportPath::Named(_) => true,
        }
    }
}
