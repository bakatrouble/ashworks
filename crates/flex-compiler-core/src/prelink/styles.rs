//! `_<Class>_Styles` body from the linked SWCs' `defaults.css` (StyleDef
//! port) for the prelink batch.

use super::DependencyPreLink;
use super::reach;
use crate::{CompilationUnit, generated};

impl DependencyPreLink {
    /// `_<Class>_Styles` body from the linked SWCs' `defaults.css`, reachable
    /// from the units compiled so far. `None` without an SWC libpath (the
    /// hermetic stub is used then).
    pub(super) fn styles_text(
        &self,
        class: &str,
        units: &[CompilationUnit],
    ) -> Option<generated::StylesBody> {
        let swc = self.swc.as_ref()?;
        let manifest = reach::manifest(swc);
        // All unit dependencies root the walk (not only the
        // inheritance/style/expression-kinded ones `root_deps` keeps):
        // adapter-recorded deps (CSS `ClassReference` pulls, framework
        // module deps) carry no kind code, and excluding them starves
        // CSS-root styles of every linked sheet's blocks.
        let roots: Vec<String> = units
            .iter()
            .flat_map(|unit| {
                unit.dependencies
                    .iter()
                    .cloned()
                    .chain(unit.definitions.iter().cloned())
            })
            .collect();
        let reachable = reach::reachable_with_skins(swc, roots);
        // Linked libraries' `defaults.css` only; identical sheets (the same
        // library reached twice) count once.
        let mut sheets: Vec<(String, String, Vec<String>)> = Vec::new();
        for location in swc.locations() {
            if !reach::swc_linked(swc, location, &reachable) {
                continue;
            }
            let Some(cached) = swc.cache_location(location) else {
                continue;
            };
            let Some(bytes) = cached.archive.entries.get("defaults.css") else {
                continue;
            };
            let text = String::from_utf8_lossy(bytes).into_owned();
            if !sheets.iter().any(|(_, existing, _)| existing == &text) {
                let entries = cached.archive.entries.keys().cloned().collect();
                sheets.push((location.clone(), text, entries));
            }
        }
        Some(generated::styles_body(&generated::StyleBodyInput {
            class_name: &generated::styles_class(class),
            sheets: &sheets,
            manifest: &manifest,
            reachable: &reachable,
            advanced: super::rsl_harvest::qualified_type_selectors(&self.config),
        }))
    }
}
