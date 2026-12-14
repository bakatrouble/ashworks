//! Real `PreLink` step: dependency-driven source injection + version stamp.
//!
//! Java sources: `flex2.compiler.PreLink` (interface), `flex2.tools.PreLink`
//! (`run` returning whether new sources arrived, `postRun` emitting
//! synthetic link-in units), driven by `CompilerAPI.compile`'s
//! `count < 1000` loop, fed by `getMessagingClasses` / `getIncludeClasses` /
//! `getIncludeResources`.
//!
//! [`DependencyPreLink`] covers the dependency-injection core over
//! [`crate::resolve`] discovery plus the generated units `postRun`
//! contributes in Java (`FlexInit`, the SystemManager / FlexModuleFactory
//! loader subclass, `_Styles`, `_CompiledResourceBundleInfo`,
//! `…WatcherSetupUtil`, resource modules — see [`crate::codegen`]).
//! Explicit `mixins` model the include-passes (`--includes`, messaging
//! classes) as always-injected QNames.
//!
//! Gaps (linker-crate work, noted not hidden): RSL/FRM wiring, font
//! snapshot embedding, style-dependency loop, license-map classes,
//! `displayWarnings` replay. Embed asset classes (`_class_embed_css_…`)
//! need Java-hash names from the media transcoders. The version stamp
//! stands in for `PreLink`'s remaining synthetic units.

use std::collections::{HashMap, HashSet};

use crate::codegen::{self, PreLinkConfig};
use crate::{
    CompilationUnit, CompilerContext, PreLink, Source, SourcePath, SymbolTable, Workflow,
    resolve::{SwcLibpath, discover_missing_sources},
};

mod batch;
mod extra_units;
pub mod flexinit_harvest;
mod fonts_harvest;
mod harvest;
mod helpers;
mod main_role;
mod reach;
mod rsl_harvest;
mod styles;
mod wave_graph;
pub mod wave_order;

use main_role::{MainRole, find_main};
/// Dependency-driven pre-link: injects missing sources, then stamps.
///
/// Construct with the project [`SourcePath`] (+ optional [`SwcLibpath`]) and
/// hand to [`crate::Driver::compile`] as the `PreLink`. The driver's
/// `PreLink` loop re-batches after every injection round, so injected units
/// compile before link handoff — exactly the Java `run` → `batch` cycle.
#[derive(Debug, Default)]
pub struct DependencyPreLink {
    /// Where missing QName dependencies are searched.
    pub source_path: SourcePath,
    /// SWC definitions that satisfy dependencies without new sources.
    pub swc: Option<SwcLibpath>,
    /// Always-injected QNames (`--includes` / messaging classes).
    pub mixins: Vec<String>,
    /// Generated-unit knobs (frames, keep-generated, locales…).
    pub config: PreLinkConfig,
    injected: HashSet<String>,
    /// Last injected text per generated source: a recomputed styles body
    /// replaces the injected one (fixed point) when it only gains blocks.
    injected_code: HashMap<String, String>,
    stamped: bool,
    /// Generated embed classes the styles bodies bind; each styles unit
    /// depends on them (bare references inside the body add no edge).
    embed_classes: Vec<String>,
    /// Rendered SWC-stylesheet warnings from the styles harvest
    /// (compatibility < 4.0 selector conditions), attached to the
    /// main unit's diagnostics once by `inject_generated`.
    styles_warnings: Vec<String>,
    styles_warnings_attached: bool,
    initial_sources: Vec<String>,
}

impl DependencyPreLink {
    #[must_use]
    pub fn new(source_path: SourcePath) -> Self {
        DependencyPreLink {
            source_path,
            swc: None,
            mixins: Vec::new(),
            config: PreLinkConfig::default(),
            injected: HashSet::new(),
            injected_code: HashMap::new(),
            stamped: false,
            embed_classes: Vec::new(),
            styles_warnings: Vec::new(),
            styles_warnings_attached: false,
            initial_sources: Vec::new(),
        }
    }

    #[must_use]
    pub fn with_swc(mut self, swc: SwcLibpath) -> Self {
        self.swc = Some(swc);
        self
    }

    /// Override the generated-unit knobs (frames, `-keep-generated`,
    /// locales, main-source pin, …). The CLI wires its config here;
    /// defaults keep hermetic (SDK-less) runs working.
    #[must_use]
    pub fn with_config(mut self, config: PreLinkConfig) -> Self {
        self.config = config;
        self
    }

    /// Register an always-injected QName (mirrors `--includes` roots).
    pub fn add_mixin(&mut self, qname: impl Into<String>) {
        self.mixins.push(qname.into());
    }

    /// The main (target) unit's role, driving which generated units apply.
    fn main_role(&self, sources: &[Source], units: &[CompilationUnit]) -> Option<MainRole> {
        find_main(
            sources,
            units,
            self.config.main_source.as_deref(),
            &self.source_path.directories,
        )
    }

    /// Inject the generated units for the main role as inline ASC sources.
    /// Idempotent via `injected`; returns `true` when sources were added
    /// (the driver re-batches and compiles them through the adapters).
    fn inject_generated(
        &mut self,
        sources: &mut Vec<Source>,
        units: &mut Vec<CompilationUnit>,
    ) -> bool {
        let Some(role) = self.main_role(sources, units) else {
            return false;
        };
        // Defer until a real (non-generated) unit has finished compiling:
        // the styles body is reachability-filtered, and an empty unit set
        // would keep only global/class-only blocks (losing e.g. the
        // CursorManager block whose skins the closure then misses).
        let main_compiled = sources
            .iter()
            .filter(|source| source.owner != "PreLink")
            .any(|source| units.iter().any(|unit| unit.source_name == source.name));
        if !main_compiled {
            return false;
        }
        let batch = self.generated_batch(&role, units);
        self.attach_styles_warnings(&role, units);
        if batch.is_empty() {
            return false;
        }
        let mut added = false;
        for (name, code, renamed) in batch {
            if self.injected.insert(name.clone()) {
                if name.starts_with("_class_embed_css_") {
                    self.embed_classes
                        .push(name.trim_end_matches(".as").to_string());
                }
                let _ = codegen::maybe_keep_generated(&self.config, &name, renamed, &code);
                let mut source = Source::generated(name.clone(), code.clone());
                styles::apply_generated_debug_flags(&mut source);
                sources.push(source);
                self.injected_code.insert(name, code);
                added = true;
            } else if name.ends_with("_Styles.as") || name.contains("_FlexInit-generated.as") {
                // Recomputed styles bodies and FlexInit converge to a
                // fixed point as reachability grows (embed-class units
                // such as FXG text wrappers compile in later rounds):
                // replace the injected unit when the new body only gains
                // selector blocks / accessibility implementations
                // (monotonic, so this fires a bounded number of times),
                // then recompile it.
                let replace = match self.injected_code.get(&name) {
                    Some(old) => {
                        old != &code
                            && generated_growth_key(&name, old)
                                .is_subset(&generated_growth_key(&name, &code))
                    }
                    None => false,
                };
                if replace {
                    // Keep the saved generated source in sync with the
                    // recompiled body (first injection wrote round-1 text).
                    let _ = codegen::maybe_keep_generated(&self.config, &name, renamed, &code);
                    if let Some(source) = sources.iter_mut().find(|source| source.name == name) {
                        source.inline_text = Some(code.clone());
                    }
                    self.injected_code.insert(name.clone(), code);
                    units.retain(|unit| unit.source_name != name);
                    added = true;
                }
            }
        }
        added
    }
}

/// Fixed-point growth key for injected-unit replacement: selector-block
/// headers for `_Styles` bodies, accessibility implementation calls for
/// FlexInit bodies (both monotone as harvest reachability grows).
fn generated_growth_key(name: &str, code: &str) -> HashSet<String> {
    if name.ends_with("_Styles.as") {
        style_blocks(code)
    } else {
        code.lines()
            .map(str::trim)
            .filter_map(|line| line.strip_suffix(".enableAccessibility();"))
            .map(str::to_string)
            .collect()
    }
}

/// Selector-block headers (`// global`, `// .errorTip`, …) of a generated
/// `_Styles` body, for the fixed-point superset check.
fn style_blocks(code: &str) -> HashSet<String> {
    code.lines()
        .map(str::trim_start)
        .filter_map(|line| line.strip_prefix("// "))
        .filter(|header| !header.contains("://"))
        .map(str::to_string)
        .collect()
}

impl PreLink for DependencyPreLink {
    fn set_initial_sources(&mut self, sources: &[String]) {
        self.initial_sources = sources.to_vec();
    }
    /// Inject mixin roots + dependencies discovered from finished units.
    /// Returns `true` when new sources arrived (driver re-batches).
    fn run(&mut self, sources: &mut Vec<Source>, units: &mut Vec<CompilationUnit>) -> bool {
        let mut added = false;
        // Mixin / include pass: resolve each mixin once.
        for mixin in self.mixins.clone() {
            if self.injected.contains(&mixin)
                || helpers::already_have(sources, &SymbolTable::default(), &mixin)
            {
                continue;
            }
            // Mixins resolve against the source path only (SWC mixins are
            // already linked — nothing to inject).
            if let Some(resolved) = self.source_path.resolve_source(&mixin) {
                self.injected.insert(mixin);
                sources.push(resolved);
                added = true;
            }
        }
        // Custom preloader class (`preloader="…"` root attribute): the
        // generated loader imports it, so its source must be staged in
        // the same round the loader lands (SWC preloaders resolve via
        // the seeded catalog and need nothing here).
        let preloader = self.config.preloader.clone().or_else(|| {
            units
                .iter()
                .find_map(|unit| unit.context.get("mxml.preloader"))
                .map(str::to_string)
        });
        if let Some(preloader) = preloader
            && !self.injected.contains(&preloader)
            && !helpers::already_have(sources, &SymbolTable::default(), &preloader)
            && let Some(resolved) = self.source_path.resolve_source(&preloader)
        {
            self.injected.insert(preloader);
            sources.push(resolved);
            added = true;
        }
        // `runtimeDPIProvider="…"` root attribute: the generated loader
        // imports it (after the base import, before the preloader), so
        // its source must be staged the same way as the preloader's.
        let dpi = self.config.runtime_dpi_provider.clone().or_else(|| {
            units
                .iter()
                .find_map(|unit| unit.context.get("mxml.runtimeDPIProvider"))
                .map(str::to_string)
        });
        if let Some(dpi) = dpi
            && !self.injected.contains(&dpi)
            && !helpers::already_have(sources, &SymbolTable::default(), &dpi)
            && let Some(resolved) = self.source_path.resolve_source(&dpi)
        {
            self.injected.insert(dpi);
            sources.push(resolved);
            added = true;
        }
        // Dependency pull: units' missing deps become new sources.
        // Companion renderer units already injected above provide their
        // classes — don't re-stage the original MXML from the source path.
        let symbols = helpers::provided_symbols(&*units);
        let fresh = discover_missing_sources(
            &*units,
            sources,
            &symbols,
            Some(&self.source_path),
            self.swc.as_ref(),
        );
        for source in fresh {
            if self.injected.insert(source.name.clone()) {
                sources.push(source);
                added = true;
            }
        }
        // `[Embed]` asset classes the units declare (generated sources).
        for unit in units.iter() {
            for (qname, code) in &unit.embed_classes {
                // Generated-unit names are file paths in the
                // reference (package dots as separators), e.g.
                // `fxg/views/x14_Text<HASH>.as` for FXG text
                // wrappers (staged link-report evidence).
                let name = format!("{}.as", qname.replace('.', "/"));
                if self.injected.insert(name.clone()) {
                    let mut source = Source::generated(name, code.clone());
                    styles::apply_generated_debug_flags(&mut source);
                    sources.push(source);
                    added = true;
                }
            }
        }
        // Generated units (FlexInit / loader / styles / bundle info /
        // watcher setup / resource module): injected as inline ASC sources
        // so the driver's re-batch compiles them through the real
        // asc→abc path, exactly like any other source.
        if self.inject_generated(sources, units) {
            added = true;
        }
        added
    }

    /// Emit the synthetic version-stamp unit once (linker input), mirroring
    /// the generated `_version` / mixin units `postRun` appends.
    fn post_run(&mut self, units: &mut Vec<CompilationUnit>) {
        for unit in units.iter_mut() {
            if unit.source_name.ends_with("_Styles.as") {
                for class in &self.embed_classes {
                    unit.add_dependency(class.clone());
                }
            }
            // A stylesheet main's unit depends on its own `_<Stem>_Styles`
            // body (reference `Main.css` dep edge). Only the generated styles
            // unit of this stem counts, so framework stylesheets stay out.
            let is_css = std::path::Path::new(&unit.source_name)
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("css"));
            if is_css {
                let styles = codegen::styles_class(&codegen::css_stem(&unit.source_name));
                if self.injected.contains(&format!("{styles}.as")) {
                    unit.add_dependency(styles);
                }
            }
        }
        if self.stamped {
            return;
        }
        self.stamped = true;
        // Real (if trivial) ABC for the stamp class, so the linker never
        // sees non-ABC bytes from this crate. The fixed source always emits;
        // a failure here is a programming error, not input fallible.
        #[allow(
            clippy::expect_used,
            reason = "fixed stamp source always emits ABC; failure is a programming error"
        )]
        let bytes =
            crate::abc_emit::emit_version_stamp_abc().expect("fixed stamp source must emit ABC");
        units.push(CompilationUnit {
            source_name: "_framework_version".into(),
            workflow: {
                let mut workflow = Workflow::default();
                workflow.mark_done();
                workflow
            },
            context: {
                let mut context = CompilerContext::default();
                context.set("prelink.version_stamp", "4.16.1");
                context.set("abc.bytes", bytes.len().to_string());
                context
            },
            bytes: Some(bytes),
            definitions: vec!["_FrameworkVersion".to_string()],
            defined_classes: vec![(String::new(), "_FrameworkVersion".to_string())],
            referenced_names: std::collections::HashSet::new(),
            placeholders: Vec::new(),
            interface_first_dep: false,
            implements_interfaces: Vec::new(),
            implements_entry_ordinal: 0,
            class_census: Vec::new(),
            external_classes: abc::emitter::ExternalClasses::default(),
            dependencies: Vec::new(),
            dependency_kinds: Vec::new(),
            generated_text: Some("public class _FrameworkVersion {}".to_string()),
            diagnostics: Vec::new(),
            mixins: Vec::new(),
            extra_classes: Vec::new(),
            resource_bundle_history: Vec::new(),
            resource_bundles: Vec::new(),
            assets: Vec::new(),
            embeds: Vec::new(),
            embed_classes: Vec::new(),
            mxml_components: Vec::new(),
            mxml_known_defs: Vec::new(),
        });
    }
}
