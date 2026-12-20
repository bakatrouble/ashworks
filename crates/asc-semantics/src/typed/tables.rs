//! Driver-side shared cross-unit tables ([`SharedTables`]):
//! merging finished resolutions into one symbol table.

use super::{ClassCatalog, ClassView};
use std::collections::HashMap;

/// An owned, driver-side shared symbol table built by merging any number of
/// finished [`crate::semantics::Resolution`]s (plus SWC seeds, which the
/// driver adds as [`ClassView`]s through the same boundary).
///
/// This is the "shared symbol table across units": adapters resolve each
/// unit alone, merge into one `SharedTables`, then re-check with
/// [`crate::semantics::Resolver::finish_with_catalog`] so staged siblings
/// resolve instead of warning.
#[derive(Clone, Debug, Default)]
pub struct SharedTables {
    classes: HashMap<String, ClassView>,
}

impl SharedTables {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Insert one class/interface view (dotted or colon-form QName).
    pub fn insert(&mut self, view: ClassView) {
        self.classes.insert(view.qname.replace(':', "."), view);
    }

    /// Merge one finished resolution's package tables (classes + interfaces
    /// with their bases and member names).
    pub fn insert_resolution(&mut self, resolution: &crate::semantics::Resolution) {
        for symbols in resolution.packages.values() {
            for (infos, is_interface) in [
                (symbols.classes.values().collect::<Vec<_>>(), false),
                (symbols.interfaces.values().collect::<Vec<_>>(), true),
            ] {
                for info in infos {
                    self.insert(ClassView {
                        qname: info.fqname.clone(),
                        base: info
                            .base
                            .as_ref()
                            .map(ash_asc_parser::ast::TypeRef::qualified),
                        interfaces: if is_interface {
                            info.bases
                                .iter()
                                .map(ash_asc_parser::ast::TypeRef::qualified)
                                .collect()
                        } else {
                            info.interfaces
                                .iter()
                                .map(ash_asc_parser::ast::TypeRef::qualified)
                                .collect()
                        },
                        members: info.sorted_member_names(),
                        member_details: info.member_details.clone(),
                        is_interface,
                        is_final: info.is_final,
                        is_dynamic: info.is_dynamic,
                        partial_traits: false,
                    });
                }
            }
        }
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.classes.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.classes.is_empty()
    }

    #[must_use]
    pub fn contains(&self, qname: &str) -> bool {
        let dotted = qname.replace(':', ".");
        self.classes.contains_key(&dotted)
    }
}

impl crate::semantics::DefinitionCatalog for SharedTables {
    fn has_definition(&self, qname: &str) -> bool {
        self.contains(qname)
    }

    fn has_package(&self, package: &str) -> bool {
        let prefix = format!("{package}.");
        self.classes.keys().any(|k| k.starts_with(&prefix))
    }
}

impl ClassCatalog for SharedTables {
    fn class_view(&self, qname: &str) -> Option<ClassView> {
        let dotted = qname.replace(':', ".");
        // Default-package entries insert under their colon form
        // (`:Holder` → `.Holder`); a bare lookup must find them.
        self.classes
            .get(&dotted)
            .or_else(|| self.classes.get(&format!(".{dotted}")))
            .cloned()
    }

    fn resolve_class(&self, package_hint: Option<&str>, short: &str) -> Option<ClassView> {
        if let Some(pkg) = package_hint
            && !pkg.is_empty()
        {
            let qname = format!("{pkg}.{short}");
            if let Some(view) = self.classes.get(&qname) {
                return Some(view.clone());
            }
        }
        // Any package: first QName (alphabetical) for determinism.
        let mut hits: Vec<&String> = self
            .classes
            .keys()
            .filter(|k| k.rsplit('.').next() == Some(short))
            .collect();
        hits.sort();
        hits.into_iter()
            .next()
            .and_then(|k| self.classes.get(k))
            .cloned()
    }
}

#[expect(
    clippy::implicit_hasher,
    reason = "concrete driver-side table; the standard hasher is fixed"
)]
impl ClassCatalog for HashMap<String, ClassView> {
    fn class_view(&self, qname: &str) -> Option<ClassView> {
        self.get(&qname.replace(':', ".")).cloned()
    }
}
