//! Semantics: import resolution checks for the resolver driver
//! (`resolveImportStatements` shape, `As3Compiler.java:611-616`).

use super::core::{ImportUse, Resolver, is_external, split_dotted};
use super::deps::{DefinitionCatalog, normalize_qname};
use super::symbols::{Diagnostic, Severity};
use super::util::{package_has, position_trailer};
use crate::diag::AscCode;

impl Resolver {
    pub(crate) fn check_import(
        &mut self,
        import: &ImportUse,
        catalog: Option<&dyn DefinitionCatalog>,
    ) {
        if is_external(&import.path) {
            return;
        }
        if !self.import_ok(&import.path, import.wildcard, catalog) {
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

    /// Shared import-resolvability test: external prefixes always resolve;
    /// explicit paths need a known package item (local tables or the shared
    /// catalog); wildcards need a known package (local tables or the
    /// catalog's package index); top-level `import Foo;` is accepted as
    /// dynamic.
    pub(crate) fn import_ok(
        &self,
        path: &str,
        wildcard: bool,
        catalog: Option<&dyn DefinitionCatalog>,
    ) -> bool {
        if is_external(path) {
            return true;
        }
        if wildcard {
            let package = path.trim_end_matches(".*");
            self.packages.contains_key(package) || catalog.is_some_and(|c| c.has_package(package))
        } else if let Some((pkg, item)) = split_dotted(path) {
            self.packages.get(pkg).is_some_and(|p| package_has(p, item))
                || catalog.is_some_and(|c| c.has_definition(&normalize_qname(path)))
        } else {
            // `import Foo;` — a top-level name; accept (dynamic).
            true
        }
    }
}
