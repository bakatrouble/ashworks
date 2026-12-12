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

mod file;
pub mod strict;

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

/// Errors for config loading / resolution.
#[derive(Debug)]
pub enum ConfigError {
    Io(String),
    Xml(String),
    Bool(String),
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

/// CLI overrides for the covered subset. `None` = flag absent = keep lower
/// layer, mirroring the CLI-on-top re-parse in `Mxmlc.processConfiguration`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CliOverrides {
    pub target_player: Option<String>,
    pub swf_version: Option<String>,
    pub output: Option<String>,
    pub debug: Option<bool>,
    pub optimize: Option<bool>,
    pub strict: Option<bool>,
    pub accessible: Option<bool>,
    pub locale: Option<Vec<String>>,
    pub library_path: Option<Vec<String>>,
    pub keep_generated_actionscript: Option<bool>,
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
            if let Some(v) = compiler.accessible {
                c.accessible =
                    Tracked::new(file::parse_bool("compiler.accessible", &v)?, Source::File);
            }
            if let Some(v) = compiler.strict {
                c.strict = Tracked::new(file::parse_bool("compiler.strict", &v)?, Source::File);
            }
            if let Some(v) = compiler.as3 {
                c.as3 = Tracked::new(file::parse_bool("compiler.as3", &v)?, Source::File);
            }
            if let Some(v) = compiler.es {
                c.es = Tracked::new(file::parse_bool("compiler.es", &v)?, Source::File);
            }
            if let Some(v) = compiler.optimize {
                c.optimize = Tracked::new(file::parse_bool("compiler.optimize", &v)?, Source::File);
            }
            if let Some(v) = compiler.omit_trace_statements {
                c.omit_trace_statements = Tracked::new(
                    file::parse_bool("compiler.omit-trace-statements", &v)?,
                    Source::File,
                );
            }
            if let Some(v) = compiler.debug {
                c.debug = Tracked::new(file::parse_bool("compiler.debug", &v)?, Source::File);
            }
            if let Some(v) = compiler.show_actionscript_warnings {
                c.show_actionscript_warnings = Tracked::new(
                    file::parse_bool("compiler.show-actionscript-warnings", &v)?,
                    Source::File,
                );
            }
            if let Some(v) = compiler.keep_generated_actionscript {
                c.keep_generated_actionscript = Tracked::new(
                    file::parse_bool("compiler.keep-generated-actionscript", &v)?,
                    Source::File,
                );
            }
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

    /// Layer CLI flags on top (`CommandLineConfigurator` second pass).
    /// Path lists from the CLI are used verbatim (Java resolves them
    /// against the working directory; no token expansion on this pass).
    pub fn apply_cli(&mut self, cli: &CliOverrides) {
        if let Some(v) = &cli.target_player {
            self.target_player = Tracked::new(v.clone(), Source::Cli);
        }
        if let Some(v) = &cli.swf_version {
            self.swf_version = Tracked::new(v.clone(), Source::Cli);
        }
        if let Some(v) = &cli.output {
            self.output = Some(Tracked::new(v.clone(), Source::Cli));
        }
        let c = &mut self.compiler;
        if let Some(v) = cli.debug {
            c.debug = Tracked::new(v, Source::Cli);
        }
        if let Some(v) = cli.optimize {
            c.optimize = Tracked::new(v, Source::Cli);
        }
        if let Some(v) = cli.strict {
            c.strict = Tracked::new(v, Source::Cli);
        }
        if let Some(v) = cli.accessible {
            c.accessible = Tracked::new(v, Source::Cli);
        }
        if let Some(v) = cli.keep_generated_actionscript {
            c.keep_generated_actionscript = Tracked::new(v, Source::Cli);
        }
        if let Some(v) = &cli.locale {
            c.locale = Tracked::new(v.clone(), Source::Cli);
        }
        if let Some(v) = &cli.library_path {
            c.library_path = Tracked::new(v.clone(), Source::Cli);
        }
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
