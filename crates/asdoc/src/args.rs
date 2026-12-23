//! Typed `asdoc` configuration (the covered configuration-variable
//! set, `ASDocConfiguration.java` + inherited tool/compiler vars).
//!
//! This is the library's config value: the legacy adapter in
//! `ashworks-compat` owns the argv grammar that produces it (clap
//! derive over normalized Java spellings, `ash_config::normalize`,
//! boolean `require_equals` — see the adapter's `args`/`clap_args`
//! modules there). Setter/validate-time checks live in
//! [`crate::validate`].

/// Resolved `asdoc` configuration (typed config; see module docs).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "boolean configuration variables (keep-xml/skip-xsl/version/…) are independent Java toggles"
)]
pub struct AsdocConfig {
    /// `-doc-sources` (alias `-ds`): directories/files of `.as`/`.mxml`.
    pub doc_sources: Vec<String>,
    /// `-doc-classes` (alias `-dc`): keep-list of dotted class names.
    /// With `-source-path`/`-doc-sources` roots it selects types from
    /// those sources; otherwise SWC catalog selection applies
    /// (`swcinput`).
    pub doc_classes: Vec<String>,
    /// `-doc-namespaces` (alias `-dn`): namespace URIs to document
    /// through `-namespace` manifest mappings.
    pub doc_namespaces: Vec<String>,
    /// `-namespace` / `-compiler.namespaces.namespace`: `uri,manifest`
    /// pairs (raw values, flattened to pairs by `manifest`).
    pub namespaces: Vec<String>,
    /// `-output` (alias `-o`); default `asdoc-output` in the cwd
    /// (`DefaultsConfigurator.loadASDocDefaults` sets the variable
    /// to `asdoc-output` before `validate` absolutizes it).
    pub output: Option<String>,
    pub main_title: Option<String>,
    pub window_title: Option<String>,
    pub footer: Option<String>,
    /// `-exclude-classes`: dotted class names to drop.
    pub exclude_classes: Vec<String>,
    /// `-exclude-sources`: files/directories to skip while walking.
    pub exclude_sources: Vec<String>,
    /// `-exclude-dependencies` (reference rejects it with doc-sources,
    /// `ASDocConfiguration.java:102-105`).
    pub exclude_dependencies: bool,
    /// `-keep-xml`: accepted; XML is always kept by this tool
    /// (documented divergence, see crate docs).
    pub keep_xml: bool,
    /// `-skip-xsl`: emit only the machine-readable model, no HTML
    /// (`ASDoc.java:115-124`).
    pub skip_xsl: bool,
    /// `-source-path` / `-compiler.source-path` roots searched when
    /// `-doc-classes`/`-doc-namespaces` select without doc-sources.
    pub source_path: Vec<String>,
    /// `-compiler.library-path` (aliases `-l`, `-library-path`):
    /// SWCs loaded for selection/dependency context.
    pub library_path: Vec<String>,
    /// `-compiler.external-library-path` (aliases `-el`,
    /// `-external-library-path`): SWCs loaded, not linked (no link
    /// step exists here; both lists feed the same read path).
    pub external_library_path: Vec<String>,
    /// `-compiler.doc`: the reference forces it true (`AsDocAPI
    /// .java:230-234`); recorded, otherwise ignored.
    pub compiler_doc: Option<bool>,
    /// `-warnings` (`ToolsConfiguration`, default true): gates the
    /// `NotFound` warnings on stderr.
    pub warnings: Option<bool>,
    /// `-lenient`: accepted; the XSL stage it gates is deferred.
    pub lenient: bool,
    /// `-date-in-footer` (default true in Java): accepted; the
    /// minimal HTML carries no date stamp (determinism).
    pub date_in_footer: Option<bool>,
    /// `-include-lookup-only`: SWC manifest-only entries selection.
    pub include_lookup_only: bool,
    /// `-restore-builtin-classes`: internal switch (documented gap:
    /// builtin `Object_ASDoc` shims are not modelled).
    pub restore_builtin_classes: bool,
    /// `-include-all-for-asdoc`: internal SWC selection switch.
    pub include_all_for_asdoc: bool,
    /// `-packages.package=name,description` entries (raw, unsplit).
    pub packages_package: Vec<String>,
    /// `-templates-path`: validated as a directory when given;
    /// XSL rendering is deferred (minimal HTML is emitted instead).
    pub templates_path: Option<String>,
    /// `-examples-path`: validated as a directory when given;
    /// example expansion is deferred.
    pub examples_path: Option<String>,
    /// `-package-description-file`: validated as a file when given;
    /// parsing is deferred.
    pub package_description_file: Option<String>,
    /// `-left-frameset-width` (`int`, Java default `-1`).
    pub left_frameset_width: Option<i32>,
    /// `-load-config` files layered below the CLI (`flex-config`).
    pub load_config: Vec<String>,
    pub flexlib: Option<String>,
    pub configname: Option<String>,
}

impl AsdocConfig {
    /// Output directory (default `asdoc-output`).
    #[must_use]
    pub fn output_dir(&self) -> &str {
        self.output.as_deref().unwrap_or("asdoc-output")
    }

    /// Effective `-warnings` (Java field default true).
    #[must_use]
    pub fn warnings_enabled(&self) -> bool {
        self.warnings.unwrap_or(true)
    }

    /// Parsed `-packages.package` entries as `(name, description)`;
    /// entries without a comma carry an empty description.
    #[must_use]
    pub fn package_descriptions(&self) -> Vec<(String, String)> {
        self.packages_package
            .iter()
            .map(|entry| match entry.split_once(',') {
                Some((name, desc)) => (name.trim().to_string(), desc.trim().to_string()),
                None => (entry.trim().to_string(), String::new()),
            })
            .collect()
    }
}
