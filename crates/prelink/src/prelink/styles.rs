//! `_<Class>_Styles` body from the linked SWCs' `defaults.css` (StyleDef
//! port) for the prelink batch.

use std::collections::HashSet;

use super::DependencyPreLink;
use super::main_role::MainRole;
use super::reach;
use crate::codegen;
use ash_resolve::{CompilationUnit, ReportedCode};

/// Java re-parses each SWC sheet on every PreLink pass, and
/// `addDefaultsCssFiles` accumulates the same sheet again on each pass
/// (1 + 2 + 3 parses for a generated Styles class). The reference emits
/// each legacy condition warning six times; `styles_warnings` is attached
/// once per compile, so replay the sheet this many times rather than
/// depending on the port's shorter PreLink loop.
const LEGACY_SHEET_REPLAYS: usize = 6;

/// Cumulative parses of one SWC `defaults.css` sheet in the generated
/// styles source. Java `PreLink.processMainUnit` (`PreLink.java:394-405,429`)
/// re-locates style defaults and re-runs `loadDefaultStyles` per pass;
/// `addDefaultsCssFiles` prepends the located set each pass
/// (`CompilerConfiguration.java:2212-2218`), so the list holds 1 copy on
/// pass 1 and 2 on pass 2. The source regenerated on pass 2 therefore
/// carries 1 + 2 = 3 parses of each SWC sheet: properties overwrite in
/// the map, `*Effect` pushes append per parse (`StyleDef.java:566-578`).
const SWC_SHEET_REPLAYS: usize = 3;

/// Theme sheets sit in a fixed list (`addThemeCssFiles`,
/// `CompilerConfiguration.java:2266-2269`) parsed once per pass by
/// `StylesContainer.loadDefaultStyles` (`StylesContainer.java:812-822`),
/// so the pass-2 regeneration carries 1 + 1 = 2 parses.
const THEME_SHEET_REPLAYS: usize = 2;

// Per-source debuggability for generated units is set at creation
// from the Java creation sites (`Source::generated_with_kind`, see
// `GeneratedKind`): FlexInit/Styles/bundle-info/CSS+font embed
// assets non-debuggable, loader/factory sources verbatim DebugFile.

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
            MainRole::MxmlLoader { class, .. } | MainRole::MxmlComponent { class, .. } => {
                class.clone()
            }
            MainRole::Css { stem } => stem.clone(),
            MainRole::As { window } => window.clone().unwrap_or_default(),
        };
        let suffix = format!(".{class}");
        let index = units
            .iter()
            .position(|unit| {
                unit.defs.definitions().any(|d| {
                    let dotted = d.to_string();
                    dotted == class || dotted.ends_with(&suffix)
                })
            })
            .unwrap_or(0);
        if let Some(unit) = units.get_mut(index) {
            crate::diag::push_blocks(&mut unit.diags, warnings);
        }
    }

    /// `_<Class>_Styles` body from the linked SWCs' `defaults.css`, reachable
    /// from the units compiled so far. `None` without an SWC libpath (the
    /// hermetic stub is used then).
    pub(super) fn styles_text(
        &mut self,
        class: &str,
        units: &[CompilationUnit],
    ) -> Option<codegen::StylesOutput> {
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
                unit.deps
                    .list
                    .iter()
                    .map(|dep| dep.name.to_string())
                    .chain(unit.defs.definitions().map(|q| q.to_string()))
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
        let mut sheets: Vec<(String, String, Vec<String>, usize)> = Vec::new();
        for location in swc.locations() {
            if !reach::swc_linked(swc, location, &reachable) {
                continue;
            }
            let Some(cached) = swc.cache_location(location) else {
                continue;
            };
            // `PreLink.locateStyleDefaults` (flex2/tools/PreLink.java:307-348):
            // prefer the version-suffixed sheet when a compatibility
            // string exists, falling back to `defaults.css`.
            let entry_names: Vec<String> = cached.archive.entries.keys().cloned().collect();
            let Some(entry) = codegen::select_defaults_css(
                &entry_names,
                self.config.compatibility_version.as_deref(),
            ) else {
                continue;
            };
            let Some(bytes) = cached.archive.entries.get(&entry) else {
                continue;
            };
            let text = String::from_utf8_lossy(bytes).into_owned();
            if !sheets.iter().any(|(_, existing, _, _)| existing == &text) {
                let entries = cached.archive.entries.keys().cloned().collect();
                sheets.push((location.clone(), text, entries, SWC_SHEET_REPLAYS));
            }
        }
        let swc_sheet_count = sheets.len();
        // Theme sheets load after the SWC defaults so they override them
        // (`StylesContainer.loadDefaultStyles`, StylesContainer.java:812-822;
        // fed from the configured `<theme>` files — `Mxmlc.java:186`
        // `addThemeCssFiles`, populated by `CompilerSwcContext.load`).
        for (origin, text) in &self.config.theme_sheets {
            if !sheets.iter().any(|(_, existing, _, _)| existing == text) {
                sheets.push((
                    origin.clone(),
                    text.clone(),
                    Vec::new(),
                    THEME_SHEET_REPLAYS,
                ));
            }
        }
        if !advanced {
            legacy_styles_warnings(&mut self.styles_warnings, &sheets, swc_sheet_count);
        }
        // Java `PreLink.locateStyleDefaults` iterates the compiled units
        // in source order (`flex2/tools/PreLink.java:317-342`), so the
        // `HashSet<VirtualFile>` insertion order `styles_body`
        // simulates is the order SWC owners are first encountered
        // through the units' dependencies (root base class first);
        // libraries reached only transitively keep libpath order.
        let mut encounter: Vec<String> = Vec::new();
        for unit in units {
            for dep in unit
                .deps
                .list
                .iter()
                .map(|dep| dep.name.to_string())
                .chain(unit.defs.definitions().map(|q| q.to_string()))
            {
                if let Some(owner) = swc.lookup_def(&dep) {
                    let location = owner.swc_location.clone();
                    if !encounter.contains(&location) {
                        encounter.push(location);
                    }
                }
            }
        }
        sheets.sort_by_key(|(location, ..)| {
            encounter
                .iter()
                .position(|seen| seen == location)
                .unwrap_or(usize::MAX)
        });
        Some(codegen::styles_output(&codegen::StyleBodyInput {
            class_name: &codegen::styles_class(class),
            sheets: &sheets,
            manifest: &manifest,
            reachable: &reachable,
            advanced,
        }))
    }
}

/// Legacy-mode selector-conversion warnings over the SWC sheets
/// (attributed to `<swc>$defaults.css(0)`), replayed per pass.
fn legacy_styles_warnings(
    warnings: &mut Vec<crate::diag::DiagnosticBlock>,
    sheets: &[(String, String, Vec<String>, usize)],
    swc_sheet_count: usize,
) {
    // Legacy selector conversion warns for every non-class
    // condition in the SWC sheets (attributed to
    // `<swc>$defaults.css(0)`); the checker runs over the
    // same linked sheets the body is built from.
    warnings.clear();
    // Warnings replay covers the SWC sheets only (theme sheets
    // attribute to their own files, harvested with the compile).
    for (location, text, _, _) in &sheets[..swc_sheet_count] {
        let check = ash_css::check_stylesheet_compat(text, false, 0, true);
        for _ in 0..LEGACY_SHEET_REPLAYS {
            for diag in &check.diags {
                if diag.level == ash_css::CheckLevel::Warning {
                    warnings.push(
                        crate::diag::DiagnosticBlock::generic(
                            &format!("{location}$defaults.css"),
                            diag.line,
                            true,
                            &diag.message,
                            &[],
                        )
                        .with_code(ReportedCode::Css),
                    );
                }
            }
        }
    }
}
