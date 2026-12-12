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
mod error;
mod file;
pub mod strict;

pub use cli_layer::CliOverrides;
pub use error::ConfigError;

use std::fmt::Write;

pub mod compat;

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
    pub show_actionscript_warnings: Tracked<bool>,
    /// `compiler.show-binding-warnings` (default true; `BindableExtension`
    /// warnings in `as3-v-metadata-00` / `as3-w-doccomments-00`).
    pub show_binding_warnings: Tracked<bool>,
    /// `compiler.show-deprecation-warnings` (field default false).
    pub show_deprecation_warnings: Tracked<bool>,
    /// `-warnings` master switch (`ToolsConfiguration.getWarnings`), the
    /// `ConsoleLogger` warning level: false hides every warning block.
    pub warnings: Tracked<bool>,
    pub keep_generated_actionscript: Tracked<bool>,
    pub locale: Tracked<Vec<String>>,
    pub library_path: Tracked<Vec<String>>,
}

/// Resolved `mxmlc` configuration (covered subset).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlexConfig {
    pub target_player: Tracked<String>,
    pub swf_version: Tracked<String>,
    /// `output` has no file/default in the covered subset; `None` means
    /// "derive from target name" like `Mxmlc.getOutputFile`.
    pub output: Option<Tracked<String>>,
    pub compiler: CompilerSection,
}

/// Token context: `-flexlib` (defaults to `application.home/frameworks` or
/// `"."` in Java; here `--flexlib` / `FLEX_HOME` / `"."`) and `-configname`
/// (default `"flex"`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenContext {
    pub flexlib: String,
    pub configname: String,
}

impl TokenContext {
    pub fn new(flexlib: impl Into<String>, configname: impl Into<String>) -> Self {
        Self {
            flexlib: flexlib.into(),
            configname: configname.into(),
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
            compiler: CompilerSection {
                accessible: tracked(false),
                strict: tracked(true),
                as3: tracked(true),
                es: tracked(false),
                optimize: tracked(true),
                omit_trace_statements: tracked(true),
                debug: tracked(false),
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
                locale: tracked(vec!["en_US".to_string()]),
                library_path: tracked(Vec::new()),
            },
        }
    }

    /// Layer a parsed `flex-config.xml` document on top of `self`
    /// (`FileConfigurator.load` pass). Tokens (`${flexlib}`,
    /// `${configname}`) in path lists are expanded with `tokens`.
    pub fn apply_file(&mut self, xml: &str, tokens: &TokenContext) -> Result<(), ConfigError> {
        let parsed: file::FileConfig =
            quick_xml::de::from_str(xml).map_err(|e| ConfigError::Xml(e.to_string()))?;

        if let Some(v) = parsed.target_player {
            self.target_player = Tracked::new(v.trim().to_string(), Source::File);
        }
        if let Some(v) = parsed.swf_version {
            self.swf_version = Tracked::new(v.trim().to_string(), Source::File);
        }
        if let Some(compiler) = parsed.compiler {
            let c = &mut self.compiler;
            apply_file_bool(
                &mut c.accessible,
                compiler.accessible.as_deref(),
                "compiler.accessible",
            )?;
            apply_file_bool(&mut c.strict, compiler.strict.as_deref(), "compiler.strict")?;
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
            if let Some(locale) = compiler.locale {
                c.locale = Tracked::new(locale.file_elements(), Source::File);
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
        let c = &self.compiler;
        let mut out = String::from("<?xml version=\"1.0\"?>\n<flex-config>\n");
        let _ = write!(
            out,
            "   <!-- {} -->\n   <target-player>{}</target-player>\n",
            self.target_player.source, self.target_player.value
        );
        let _ = write!(
            out,
            "   <!-- {} -->\n   <swf-version>{}</swf-version>\n",
            self.swf_version.source, self.swf_version.value
        );
        if let Some(output) = &self.output {
            let _ = write!(
                out,
                "   <!-- {} -->\n   <output>{}</output>\n",
                output.source, output.value
            );
        }
        out.push_str("   <compiler>\n");
        out.push_str(&file::dump_bool(
            "accessible",
            &c.accessible,
            "Turn on generation of accessible SWFs.",
        ));
        out.push_str(&file::dump_bool(
            "strict",
            &c.strict,
            "Run the AS3 compiler in strict error checking mode.",
        ));
        out.push_str(&file::dump_bool(
            "as3",
            &c.as3,
            "Use the ActionScript 3 class based object model.",
        ));
        out.push_str(&file::dump_bool(
            "es",
            &c.es,
            "Use the ECMAScript edition 3 prototype based object model.",
        ));
        out.push_str(&file::dump_bool(
            "optimize",
            &c.optimize,
            "Enable post-link SWF optimization.",
        ));
        out.push_str(&file::dump_bool(
            "omit-trace-statements",
            &c.omit_trace_statements,
            "Enable trace statement omission.",
        ));
        out.push_str(&file::dump_bool(
            "debug",
            &c.debug,
            "Turn on generation of debuggable SWFs.",
        ));
        out.push_str(&file::dump_bool(
            "show-actionscript-warnings",
            &c.show_actionscript_warnings,
            "Detect legal but potentially incorrect code.",
        ));
        out.push_str(&file::dump_bool(
            "keep-generated-actionscript",
            &c.keep_generated_actionscript,
            "Save the generated ActionScript source files.",
        ));
        let _ = write!(out, "      <!-- {} -->\n      <locale>\n", c.locale.source);
        for element in &c.locale.value {
            let _ = writeln!(out, "         <locale-element>{element}</locale-element>");
        }
        out.push_str("      </locale>\n");
        let _ = write!(
            out,
            "      <!-- {} -->\n      <library-path>\n",
            c.library_path.source
        );
        for element in &c.library_path.value {
            let _ = writeln!(out, "         <path-element>{element}</path-element>");
        }
        out.push_str("      </library-path>\n");
        out.push_str("   </compiler>\n</flex-config>\n");
        out
    }
}

/// Expand `${flexlib}` / `${configname}` tokens (the two tokens the spike
/// resolves; `{locale}`-style single-brace tokens stay verbatim — see
/// deviations doc).
#[must_use]
pub fn expand_tokens(text: &str, tokens: &TokenContext) -> String {
    text.replace("${flexlib}", &tokens.flexlib)
        .replace("${configname}", &tokens.configname)
}

// ---------------------------------------------------------------------------
/// Placeholder entry point kept from the Phase 0 skeleton.
#[must_use]
pub fn stub() -> &'static str {
    CRATE_NAME
}
