//! `_<Class>_Styles` body from the linked SWCs' `defaults.css` (StyleDef
//! port) for the prelink batch.

use std::collections::HashSet;

use super::DependencyPreLink;
use super::batch::MainRole;
use super::reach;
use crate::{CompilationUnit, Source, generated};

/// Java re-parses each SWC sheet on every PreLink pass, and
/// `addDefaultsCssFiles` accumulates the same sheet again on each pass
/// (1 + 2 + 3 parses for a generated Styles class). The reference emits
/// each legacy condition warning six times; `styles_warnings` is attached
/// once per compile, so replay the sheet this many times rather than
/// depending on the port's shorter PreLink loop.
const LEGACY_SHEET_REPLAYS: usize = 6;

/// Java per-source debuggability for generated units (PreLink /
/// StylesContainer creation sites): FlexInit, Styles, bundle-info
/// and embed asset classes are non-debuggable (no DebugFile/Line/
/// Local ops); loader/factory sources inherit the main unit's
/// flag and keep their bare TextFile name verbatim. Everything
/// else (watcher setup, resource modules) keeps the defaults.
pub(super) fn apply_generated_debug_flags(source: &mut Source) {
    let name = source.name.as_str();
    if name.contains("_FlexInit")
        || name.ends_with("_Styles.as")
        || name.contains("_CompiledResourceBundleInfo")
        || name.contains("_class_embed_css_")
        || name.contains("__embed__font_")
    {
        source.is_debuggable = false;
    } else if name.contains("_mx_managers_SystemManager.as")
        || name.contains("_mx_core_FlexModuleFactory.as")
    {
        source.debug_file_verbatim = true;
    }
}

impl DependencyPreLink {
    /// Attach the SWC-sheet warnings harvested by `styles_text` to
    /// the main unit's diagnostics, once.
    pub(super) fn attach_styles_warnings(
        &mut self,
        role: &MainRole,
        units: &mut [CompilationUnit],
    ) {
        if self.styles_warnings_attached || self.styles_warnings.is_empty() {
            return;
        }
        self.styles_warnings_attached = true;
        let warnings = std::mem::take(&mut self.styles_warnings);
        let class = match role {
            MainRole::MxmlApp { class, .. }
            | MainRole::MxmlModule { class, .. }
            | MainRole::MxmlComponent { class, .. } => class.clone(),
            MainRole::Css { stem } => stem.clone(),
            MainRole::As { window } => window.clone().unwrap_or_default(),
        };
        let suffix = format!(".{class}");
        let index = units
            .iter()
            .position(|unit| {
                unit.definitions
                    .iter()
                    .any(|d| d == &class || d.ends_with(&suffix))
            })
            .unwrap_or(0);
        if let Some(unit) = units.get_mut(index) {
            unit.diagnostics.extend(warnings);
        }
    }

    /// `_<Class>_Styles` body from the linked SWCs' `defaults.css`, reachable
    /// from the units compiled so far. `None` without an SWC libpath (the
    /// hermetic stub is used then).
    pub(super) fn styles_text(
        &mut self,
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
        let mut roots: Vec<String> = units
            .iter()
            .flat_map(|unit| {
                unit.dependencies
                    .iter()
                    .cloned()
                    .chain(unit.definitions.iter().cloned())
            })
            .collect();
        let advanced = super::rsl_harvest::qualified_type_selectors(&self.config);
        let mut reachable = reach::reachable_with_skins(swc, roots.clone());
        if !advanced {
            // Legacy class-subject blocks (`Type.class` and `.class`) are
            // emitted regardless of type reachability; their skins seed
            // the next linker round even though the owning component
            // has not been reached yet.
            let linked: HashSet<String> = swc
                .locations()
                .iter()
                .filter(|location| reach::swc_linked(swc, location.as_str(), &reachable))
                .cloned()
                .collect();
            roots.extend(reach::legacy_class_subject_skins(swc, &linked));
            reachable = reach::reachable_with_skins(swc, roots);
        }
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
        if !advanced {
            // Legacy selector conversion warns for every non-class
            // condition in the SWC sheets (attributed to
            // `<swc>$defaults.css(0)`); the checker runs over the
            // same linked sheets the body is built from.
            self.styles_warnings.clear();
            for (location, text, _) in &sheets {
                let check = flex_css::check_stylesheet_compat(text, false, 0, class, true);
                for _ in 0..LEGACY_SHEET_REPLAYS {
                    for diag in &check.diags {
                        if diag.level == flex_css::CheckLevel::Warning {
                            self.styles_warnings.push(crate::adapters::report::generic(
                                &format!("{location}$defaults.css"),
                                diag.line,
                                true,
                                &diag.message,
                                &[],
                            ));
                        }
                    }
                }
            }
        }
        Some(generated::styles_body(&generated::StyleBodyInput {
            class_name: &generated::styles_class(class),
            sheets: &sheets,
            manifest: &manifest,
            reachable: &reachable,
            advanced,
        }))
    }
}
