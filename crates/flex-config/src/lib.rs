//! `flex-config`: configuration resolution for the Flex tools.
//!
//! Two surfaces share this crate:
//!
//! - [`FlexConfig`] mirrors the Java driver's *resolution order*:
//!   `DefaultsConfigurator.loadDefaults` (baked-in defaults) →
//!   `FileConfigurator.load` of each `-load-config` file
//!   (`flex-config.xml`) → optional `<target>-config.xml` project
//!   file → CLI re-parsed on top (`Mxmlc.processConfiguration`,
//!   `CommandLineConfiguration`). The `-flexlib` / `-configname`
//!   tokens are peeked from the first CLI parse; the default config
//!   path is `${flexlib}/${configname}-config.xml`
//!   (`DefaultsConfigurator.loadMinimumDefaults` /
//!   `loadCommonDefaults`), and `${…}` tokens in file values expand
//!   through [`TokenContext`]. The covered `FlexConfig` fields are
//!   `target-player`, `swf-version`, `output`, `benchmark`,
//!   `benchmark-compiler-details`, and the `compiler` section
//!   (`accessible`, `strict`, `as3`, `es`, `optimize`,
//!   `omit-trace-statements`, `debug`, `advanced-telemetry`,
//!   `show-actionscript-warnings`, `show-binding-warnings`,
//!   `show-deprecation-warnings`, `warnings`,
//!   `keep-generated-actionscript`, `allow-source-path-overlap`,
//!   `keep-as3-metadata` (list), `locale` (list), `library-path`
//!   (list), `mobile`), the FLEX-316 slice-2 sections
//!   ([`MovieDefaultsSection`], [`SwcRslSection`],
//!   [`MetadataSection`], [`OptimizerSection`]) and the remaining
//!   compiler-affecting singles/lists — the full covered set is
//!   [`FlexConfig::TYPED_CANONICALS`]. Variables outside the
//!   covered set are ignored by this model; [`strict`] validates
//!   them separately.
//!   Every covered scalar/list records its [`Source`] so
//!   `--dump-config` can show where each value came from, mirroring
//!   how Java reports the source location of conflicting values
//!   (`ConfigurationBuffer`); `dump_xml` renders the resolved
//!   subset back as a `flex-config.xml`-shaped document.
//! - The derive-backed surfaces for the CLIs: [`defs`] holds the
//!   setting groups shared verbatim by `mxmlc` and `compc` (defined
//!   once on `#[derive(FlexConfig)]` from `flex-config-derive`),
//!   [`group`] is the runtime that generated code names (field
//!   metadata, merge/env glue), [`normalize`] applies Java argv
//!   normalization, [`convert`] converts between the flat-TOML and
//!   grouped `flex.toml` project forms, and [`compat`] owns the
//!   compat-flag models (namespaces, frames, RSL paths, resource
//!   bundles) the drivers consult.

mod canonicals;
mod cli_layer;
mod dump_helpers;
mod dump_sections;
#[path = "dump_template.generated.rs"]
mod dump_template;
mod dump_top;
mod error;
mod file;
mod file_model;
mod file_sections;
mod file_shapes;
mod locale_layer;
mod sections;
pub mod strict;

pub use sections::{
    CompilerSection, MetadataSection, MovieDefaultsSection, OptimizerSection, SwcRslSection,
};

mod tokens;
pub use tokens::TokenContext;

pub use cli_layer::CliOverrides;
pub use error::ConfigError;
pub use locale_layer::{LocaleOccurrence, fold_locale_layer, locale_occurrences_from_raw};

pub mod compat;
pub mod convert;
pub mod defs;
pub mod group;
pub mod normalize;
pub mod option_def;
pub mod option_loader;

// The `FlexConfig` derive generates code naming `::flex_config`
// (see `group`); inside this crate that path must resolve to
// ourselves for the shared `defs` groups.
extern crate self as flex_config;

/// Where a resolved value came from. Later sources win:
/// `Defaults < File < Cli`, mirroring `Mxmlc.processConfiguration`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// Baked-in defaults (`DefaultsConfigurator`).
    Defaults,
    /// A `flex-config.xml` / `<target>-config.xml` file (`FileConfigurator`).
    File,
    /// The command line (second `CommandLineConfigurator.parse` pass).
    Cli,
}

/// A resolved value that remembers which layer set it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tracked<T> {
    pub value: T,
    pub source: Source,
}

impl<T> Tracked<T> {
    pub fn new(value: T, source: Source) -> Self {
        Self { value, source }
    }
}

/// Resolved `mxmlc` configuration (covered subset:
/// [`FlexConfig::TYPED_CANONICALS`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlexConfig {
    pub target_player: Tracked<String>,
    pub swf_version: Tracked<String>,
    /// `output` has no file/default in the covered subset; `None` means
    /// "derive from target name" like `Mxmlc.getOutputFile`.
    pub output: Option<Tracked<String>>,
    /// Top-level `<benchmark>` (`Configuration.java:365-377`, field
    /// default false): creates the timing stopwatch in both tools.
    pub benchmark: Tracked<bool>,
    /// Top-level `<benchmark-compiler-details>` (`:393-406`, field
    /// default 0): driver detail level (>0 coarse, >4 per-source).
    /// Raw Java int; level mapping lives in the CLIs/core.
    pub benchmark_compiler_details: Tracked<i64>,
    pub compiler: CompilerSection,
    /// Movie defaults (`default-*`, `use-network`).
    pub movie_defaults: MovieDefaultsSection,
    /// SWC inclusion / RSL link settings.
    pub swc_rsl: SwcRslSection,
    /// SWF metadata block.
    pub metadata: MetadataSection,
    /// Stage-4 ABC optimizer flags.
    pub optimizer: OptimizerSection,
    /// `tools-locale` (unset by default).
    pub tools_locale: Option<Tracked<String>>,
    /// `projector` executable path (unset by default).
    pub projector: Option<Tracked<String>>,
    /// `generate-frame-loader` (field default true,
    /// `Configuration.java:791`).
    pub generate_frame_loader: Tracked<bool>,
    /// `licenses.license` entries (`product,serial-number`).
    pub licenses_license: Tracked<Vec<String>>,
    /// `raw-metadata` XML text (unset by default).
    pub raw_metadata: Option<Tracked<String>>,
}

fn tracked<T>(value: T) -> Tracked<T> {
    Tracked::new(value, Source::Defaults)
}

/// One `compiler.*` bool element from a config file (missing = keep).
fn apply_file_bool(
    slot: &mut Tracked<bool>,
    value: Option<&str>,
    name: &str,
) -> Result<(), ConfigError> {
    if let Some(v) = value {
        *slot = Tracked::new(file::parse_bool(name, v)?, Source::File);
    }
    Ok(())
}

impl FlexConfig {
    /// Baked-in defaults for the covered subset.
    ///
    /// Values mirror `DefaultsConfigurator.loadCommonDefaults` +
    /// `loadDefaults` (mxmlc): `target-player 11.1`, `swf-version 14`,
    /// `compiler.debug false`, `strict/as3/optimize/... true`, `es false`,
    /// locale `en_US` (Java uses the JVM default locale; pinned to
    /// `en_US` like the SDK's shipped `flex-config.xml`).
    #[must_use]
    pub fn defaults() -> Self {
        Self {
            target_player: tracked("11.1".to_string()),
            swf_version: tracked("14".to_string()),
            output: None,
            benchmark: tracked(false),
            benchmark_compiler_details: tracked(0),
            compiler: CompilerSection::defaults(),
            movie_defaults: MovieDefaultsSection::defaults(),
            swc_rsl: SwcRslSection::defaults(),
            metadata: MetadataSection::defaults(),
            optimizer: OptimizerSection::defaults(),
            tools_locale: None,
            projector: None,
            generate_frame_loader: tracked(true),
            licenses_license: tracked(Vec::new()),
            raw_metadata: None,
        }
    }

    /// Layer a parsed `flex-config.xml` document on top of `self`
    /// (`FileConfigurator.load` pass). Tokens (`${flexlib}`,
    /// `${configname}`) in path lists are expanded with `tokens`.
    pub fn apply_file(&mut self, xml: &str, tokens: &TokenContext) -> Result<(), ConfigError> {
        let parsed: file::FileConfig =
            quick_xml::de::from_str(xml).map_err(|e| ConfigError::Xml(e.to_string()))?;

        self.apply_file_top_level(&parsed)?;
        self.apply_file_sections(&parsed, tokens)?;
        if let Some(compiler) = parsed.compiler {
            let c = &mut self.compiler;
            apply_file_bool(
                &mut c.accessible,
                compiler.accessible.as_deref(),
                "compiler.accessible",
            )?;
            apply_file_bool(&mut c.strict, compiler.strict.as_deref(), "compiler.strict")?;
            apply_file_bool(
                &mut c.allow_source_path_overlap,
                compiler.allow_source_path_overlap.as_deref(),
                "compiler.allow-source-path-overlap",
            )?;
            apply_file_bool(&mut c.as3, compiler.as3.as_deref(), "compiler.as3")?;
            apply_file_bool(&mut c.es, compiler.es.as_deref(), "compiler.es")?;
            apply_file_bool(
                &mut c.optimize,
                compiler.optimize.as_deref(),
                "compiler.optimize",
            )?;
            apply_file_bool(
                &mut c.omit_trace_statements,
                compiler.omit_trace_statements.as_deref(),
                "compiler.omit-trace-statements",
            )?;
            apply_file_bool(&mut c.debug, compiler.debug.as_deref(), "compiler.debug")?;
            apply_file_bool(
                &mut c.advanced_telemetry,
                compiler.advanced_telemetry.as_deref(),
                "compiler.advanced-telemetry",
            )?;
            apply_file_bool(&mut c.mobile, compiler.mobile.as_deref(), "compiler.mobile")?;
            apply_file_bool(
                &mut c.show_actionscript_warnings,
                compiler.show_actionscript_warnings.as_deref(),
                "compiler.show-actionscript-warnings",
            )?;
            apply_file_bool(
                &mut c.show_binding_warnings,
                compiler.show_binding_warnings.as_deref(),
                "compiler.show-binding-warnings",
            )?;
            apply_file_bool(
                &mut c.show_deprecation_warnings,
                compiler.show_deprecation_warnings.as_deref(),
                "compiler.show-deprecation-warnings",
            )?;
            apply_file_bool(
                &mut c.keep_generated_actionscript,
                compiler.keep_generated_actionscript.as_deref(),
                "compiler.keep-generated-actionscript",
            )?;
            // `<locale>` occurrences (repeated elements and
            // `append="true"` included) fold with the Java rule in
            // `locale_layer` (FLEX-163); hand-scanned like
            // `keep-as3-metadata` because the serde model collapses
            // repeated elements (and rejected them as duplicates).
            let locale_occurrences = locale_layer::scan_locale_occurrences(xml);
            if !locale_occurrences.is_empty() {
                let merged = fold_locale_layer(&c.locale.value, &locale_occurrences);
                c.locale = Tracked::new(merged, Source::File);
            }
            if let Some(library_path) = compiler.library_path {
                c.library_path = Tracked::new(
                    library_path
                        .file_elements()
                        .into_iter()
                        .map(|e| expand_tokens(&e, tokens))
                        .collect(),
                    Source::File,
                );
            }
        }
        // `<keep-as3-metadata>` names union in (`cfgKeepAs3Metadata`);
        // scanned by hand (see `file::scan_keep_as3_names`).
        let scanned = file::scan_keep_as3_names(xml);
        if !scanned.is_empty() {
            let mut merged = self.compiler.keep_as3_metadata.value.clone();
            for name in scanned {
                if !merged.contains(&name) {
                    merged.push(name);
                }
            }
            self.compiler.keep_as3_metadata = Tracked::new(merged, Source::File);
        }
        Ok(())
    }

    /// Full resolution: defaults < each `files` entry in order < `cli`.
    /// `files` entries are `(xml_text, tokens)`; later files win, mirroring
    /// sequential `FileConfigurator.load` calls (`flex-config.xml` then
    /// `<target>-config.xml`).
    pub fn resolve(
        files: &[(&str, &TokenContext)],
        cli: &CliOverrides,
    ) -> Result<Self, ConfigError> {
        let mut config = Self::defaults();
        for (xml, tokens) in files {
            config.apply_file(xml, tokens)?;
        }
        config.apply_cli(cli);
        Ok(config)
    }

    /// Dump the resolved subset as a `flex-config.xml`-shaped document
    /// (`FileConfigurator.formatBuffer` equivalent for the covered fields).
    /// Each value carries an XML comment naming its [`Source`].
    #[must_use]
    pub fn dump_xml(&self) -> String {
        file::dump_xml(self)
    }
}

/// Expand `${…}` tokens iteratively (mirrors the substitute loop in
/// `ConfigurationBuffer.processValues:200-266`): built-in and custom
/// tokens resolve; unknown tokens and unclosed sequences stay verbatim
/// here (the strict walker rejects them with the reference errors
/// before this model runs). `{…}` single-brace tokens stay verbatim.
#[must_use]
pub fn expand_tokens(text: &str, tokens: &TokenContext) -> String {
    let mut out = text.to_string();
    for _ in 0..100 {
        let Some(open) = out.find("${") else { break };
        let Some(close_rel) = out[open + 2..].find('}') else {
            break;
        };
        let close = open + 2 + close_rel;
        let Some(value) = tokens.token_value(&out[open + 2..close]) else {
            break;
        };
        out.replace_range(open..=close, &value);
    }
    out
}

mod system;
pub use system::{system_property, system_property_from_options};

// ---------------------------------------------------------------------------
