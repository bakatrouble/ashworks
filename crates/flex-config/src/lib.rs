//! `flex-config`: config resolution for `mxmlc-rs` (spike, Phase 1).
//!
//! Ports the *resolution order* of the Java driver, not the whole config
//! system:
//!
//! - Java: `DefaultsConfigurator.loadDefaults` (baked-in defaults) →
//!   `FileConfigurator.load` of each `-load-config` file (`flex-config.xml`)
//!   → optional `<target>-config.xml` project file → CLI re-parsed on top
//!   (`Mxmlc.processConfiguration`, `CommandLineConfiguration`).
//! - The `-flexlib` / `-configname` tokens are peeked from the first CLI
//!   parse; the default config path is `${flexlib}/${configname}-config.xml`
//!   (`DefaultsConfigurator.loadMinimumDefaults` / `loadCommonDefaults`).
//!
//! Covered subset (enough to prove layering + `flexlib` expansion):
//! `target-player`, `swf-version`, `output`, and the `compiler` section
//! fields `accessible`, `strict`, `as3`, `es`, `optimize`,
//! `omit-trace-statements`, `debug`, `show-actionscript-warnings`,
//! `locale` (list), `library-path` (list). Everything else in a real
//! `flex-config.xml` is ignored (see deviations in
//! `docs/workflow/spike-config.md`).
//!
//! Every scalar/list records its [`Source`] so `--dump-config` can show
//! where each value came from, mirroring how Java reports the source
//! location of conflicting values (`ConfigurationBuffer`).

mod cli_layer;
#[path = "dump_template.generated.rs"]
mod dump_template;
mod error;
mod file;
mod locale_layer;
pub mod strict;

pub use cli_layer::CliOverrides;
pub use error::ConfigError;
pub use locale_layer::{LocaleOccurrence, fold_locale_layer, locale_occurrences_from_raw};

pub mod compat;
pub mod convert;
pub mod defs;
pub mod group;
pub mod normalize;

// The `FlexConfig` derive generates code naming `::flex_config`
// (see `group`); inside this crate that path must resolve to
// ourselves for the shared `defs` groups.
extern crate self as flex_config;

/// Crate identifier, mirroring the Java package family it ports.
pub const CRATE_NAME: &str = "flex-config";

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

/// Covered `compiler` section of `flex-config.xml`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompilerSection {
    pub accessible: Tracked<bool>,
    pub strict: Tracked<bool>,
    pub as3: Tracked<bool>,
    pub es: Tracked<bool>,
    pub optimize: Tracked<bool>,
    pub omit_trace_statements: Tracked<bool>,
    pub debug: Tracked<bool>,
    pub advanced_telemetry: Tracked<bool>,
    pub show_actionscript_warnings: Tracked<bool>,
    /// `compiler.show-binding-warnings` (default true:
    /// `flex2/compiler/common/CompilerConfiguration.java:1610`; gates the
    /// `BindableFirstPassEvaluator` warnings).
    pub show_binding_warnings: Tracked<bool>,
    /// `compiler.show-deprecation-warnings` (field default false).
    pub show_deprecation_warnings: Tracked<bool>,
    /// `-warnings` master switch (`ToolsConfiguration.getWarnings`), the
    /// `ConsoleLogger` warning level: false hides every warning block.
    pub warnings: Tracked<bool>,
    pub keep_generated_actionscript: Tracked<bool>,
    /// `compiler.allow-source-path-overlap` (field default false,
    /// `CompilerConfiguration.java:436`): true skips ClasspathOverlap
    /// collection in `SourcePath.addPathElements` (`:300`).
    pub allow_source_path_overlap: Tracked<bool>,
    /// `-compiler.keep-as3-metadata` names (Java `as3metadata`; empty
    /// when unset). Layers union rather than replace.
    pub keep_as3_metadata: Tracked<Vec<String>>,
    pub locale: Tracked<Vec<String>>,
    pub library_path: Tracked<Vec<String>>,
    /// `compiler.mobile` (field default false,
    /// `CompilerConfiguration.java:1355-1377`): the target runtime is
    /// a mobile device (airmobile preset sets it; selects the FXG
    /// mobile parser profile in Java — port FXG consumption tracked
    /// in `docs/workflow/air-targets.md`).
    pub mobile: Tracked<bool>,
}

/// Resolved `mxmlc` configuration (covered subset).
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
}

/// Token context: `-flexlib` (defaults to `application.home/frameworks` or
/// `"."` in Java; here `--flexlib` / `FLEX_HOME` / `"."`) and `-configname`
/// (default `"flex"`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenContext {
    pub flexlib: String,
    pub configname: String,
    /// Custom `+name=value` command-line tokens
    /// (`CommandLineConfigurator` START mode, `setToken`): user-defined
    /// `${name}` substitutions layered over the built-ins.
    pub custom_tokens: Vec<(String, String)>,
}

impl TokenContext {
    pub fn new(flexlib: impl Into<String>, configname: impl Into<String>) -> Self {
        Self {
            flexlib: flexlib.into(),
            configname: configname.into(),
            custom_tokens: Vec::new(),
        }
    }

    /// Attach custom `+name=value` tokens (later definitions win, like
    /// repeated `setToken` calls on the Java buffer).
    #[must_use]
    pub fn with_custom_tokens(mut self, custom: Vec<(String, String)>) -> Self {
        self.custom_tokens = custom;
        self
    }

    /// Token value lookup mirroring `ConfigurationBuffer.getToken`
    /// (`ConfigurationBuffer.java:274-289`): buffer tokens first
    /// (`flexlib`/`configname`/custom), then the `System.getProperty`
    /// fallback — modeled here by the well-known properties the JVM
    /// always sets. `None` means the reference throws `UNKNOWN_TOKEN`.
    #[must_use]
    pub fn token_value(&self, token: &str) -> Option<String> {
        match token {
            "flexlib" => Some(self.flexlib.clone()),
            "configname" => Some(self.configname.clone()),
            _ => {
                if let Some((_, value)) = self
                    .custom_tokens
                    .iter()
                    .rev()
                    .find(|(name, _)| name == token)
                {
                    return Some(value.clone());
                }
                system_property(token)
            }
        }
    }

    /// Default config path: `${flexlib}/${configname}-config.xml`
    /// (`DefaultsConfigurator.loadMinimumDefaults`).
    #[must_use]
    pub fn default_config_path(&self) -> String {
        format!("{}/{}-config.xml", self.flexlib, self.configname)
    }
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
    /// locale `en_US` (Java uses the JVM default locale; the spike pins
    /// `en_US` like the SDK's shipped `flex-config.xml`).
    #[must_use]
    pub fn defaults() -> Self {
        Self {
            target_player: tracked("11.1".to_string()),
            swf_version: tracked("14".to_string()),
            output: None,
            benchmark: tracked(false),
            benchmark_compiler_details: tracked(0),
            compiler: CompilerSection {
                accessible: tracked(false),
                strict: tracked(true),
                as3: tracked(true),
                es: tracked(false),
                optimize: tracked(true),
                omit_trace_statements: tracked(true),
                debug: tracked(false),
                advanced_telemetry: tracked(false),
                show_actionscript_warnings: tracked(true),
                show_binding_warnings: tracked(true),
                // `CompilerConfiguration.showDeprecationWarnings` field
                // default is false.
                show_deprecation_warnings: tracked(false),
                warnings: tracked(true),
                // Java's field default is true, but the shipped
                // `flex-config.xml` pins it false (the effective
                // reference behavior); hermetic default follows suit.
                keep_generated_actionscript: tracked(false),
                allow_source_path_overlap: tracked(false),
                keep_as3_metadata: tracked(Vec::new()),
                locale: tracked(vec!["en_US".to_string()]),
                library_path: tracked(Vec::new()),
                mobile: tracked(false),
            },
        }
    }

    /// Layer a parsed `flex-config.xml` document on top of `self`
    /// (`FileConfigurator.load` pass). Tokens (`${flexlib}`,
    /// `${configname}`) in path lists are expanded with `tokens`.
    pub fn apply_file(&mut self, xml: &str, tokens: &TokenContext) -> Result<(), ConfigError> {
        let parsed: file::FileConfig =
            quick_xml::de::from_str(xml).map_err(|e| ConfigError::Xml(e.to_string()))?;

        self.apply_file_top_level(&parsed)?;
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
/// Placeholder entry point kept from the Phase 0 skeleton.
#[must_use]
pub fn stub() -> &'static str {
    CRATE_NAME
}
