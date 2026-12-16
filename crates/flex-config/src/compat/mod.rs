//! Phase-6 compat flags owned by `flex-config` (design + thin model, no
//! driver/linker changes).
//!
//! Java counterparts:
//! - `NamespacesConfiguration.cfgNamespace` (`NamespaceMissingManifest`,
//!   `CannotOpen`, per-URI manifest accumulation in a `LinkedHashMap`).
//! - `FramesConfiguration.cfgFrame` (`BadFrameParameters`, label-first,
//!   `NameFormatter.toColon`).
//! - `Configuration.cfgRuntimeSharedLibraryPath` (`MissingArgument` for
//!   `rsl-url`), `Configuration.RslPathInfo` (`.swz` signed detection).
//! - `Mxmlc.processConfiguration` (`--flexlib` > `FLEX_HOME/frameworks` >
//!   `"."`, `configname` default `flex`, `framework` default `halo`,
//!   `+flexlib` append-style token handling).
//! - `DefaultsConfigurator.loadCommonDefaults` (theme + movie defaults).
//! - `flex2.compiler.i18n` (`.properties` resource bundles; the driver
//!   `I18n` slot itself is sibling-owned — see [`I18nBundleProvider`]).
//!
//! Error texts below are the `en` reference strings verbatim
//! (`ConfigurationException_en.properties`, `SwcException_en.properties`).
//! Callers prefix them with `{source}: Error: ` like the reference driver
//! (`command line`, `defaults`, or a config file path) and exit 1 for option
//! errors (measured against the binary SDK 4.16.1).

use std::collections::HashMap;

mod parse;
pub mod wire;

// ---------------------------------------------------------------------------
// Reference error texts (en, verbatim).
// ---------------------------------------------------------------------------

/// `NamespaceMissingManifest` body.
pub const NAMESPACE_MISSING_MANIFEST_MSG: &str =
    "the 'namespace' configuration variable requires at least one manifest file to be specified";

/// `BadFrameParameters` body for `var`.
#[must_use]
pub fn bad_frame_parameters_msg(var: &str) -> String {
    format!("'{var}' must have a label and at least one classname specified")
}

/// `CannotOpen` body for `path`.
#[must_use]
pub fn cannot_open_msg(path: &str) -> String {
    format!("unable to open '{path}'")
}

/// `MissingArgument` body for (`var`, `argument`).
#[must_use]
pub fn missing_argument_msg(var: &str, argument: &str) -> String {
    format!("configuration variable '{var}' requires a value for '{argument}'")
}

/// `SwcException.DigestsNotWritten` body (note the upstream `compatibile`
/// typo — kept byte-exact).
pub const DIGESTS_NOT_WRITTEN_MSG: &str = "A 2.0.1 compatibile SWC does not support digests. This swc may not be used with the -runtime-shared-library-path option.";

const RSL_VAR: &str = "runtime-shared-library-path";
const RSL_ARG: &str = "rsl-url";
const FRAME_VAR: &str = "frames.frame";

/// One compat-flag failure, with the config `source` the reference prints
/// (`command line`, `defaults`, or a file path).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompatError {
    /// Where the bad value came from (reference `source` column).
    pub source: String,
    /// Message body (one of the `*_MSG` constants above).
    pub message: String,
}

impl CompatError {
    pub fn new(source: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            source: source.into(),
            message: message.into(),
        }
    }

    pub fn namespace_missing_manifest(source: impl Into<String>) -> Self {
        Self::new(source, NAMESPACE_MISSING_MANIFEST_MSG)
    }

    pub fn bad_frame_parameters(source: impl Into<String>) -> Self {
        Self::new(source, bad_frame_parameters_msg(FRAME_VAR))
    }

    pub fn cannot_open(source: impl Into<String>, path: &str) -> Self {
        Self::new(source, cannot_open_msg(path))
    }

    pub fn missing_rsl_url(source: impl Into<String>) -> Self {
        Self::new(source, missing_argument_msg(RSL_VAR, RSL_ARG))
    }

    /// Reference driver line: `{source}: Error: {message}`.
    #[must_use]
    pub fn to_reference_line(&self) -> String {
        format!("{}: Error: {}", self.source, self.message)
    }
}

// Manual impls (not thiserror): the struct field is named `source` (the
// config layer, a `String`), which thiserror always treats as the implied
// `#[source]` error field — it cannot compile as-is.
impl std::fmt::Display for CompatError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.to_reference_line())
    }
}

impl std::error::Error for CompatError {}

// ---------------------------------------------------------------------------
// -namespace accumulation.
// ---------------------------------------------------------------------------

/// Per-URI manifest accumulation, insertion-ordered like Java's
/// `LinkedHashMap<uri, List<VirtualFile>>` in `NamespacesConfiguration`.
///
/// The same URI repeated appends (does not replace); resolution order is
/// first-seen URI order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NamespaceTable {
    order: Vec<String>,
    map: HashMap<String, Vec<String>>,
}

impl NamespaceTable {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Add one `-namespace` argument group: `args[0]` is the URI, the rest
    /// are manifests. Fewer than 2 elements is `NamespaceMissingManifest`
    /// (mirrors `cfgNamespace`).
    pub fn add_group(&mut self, args: &[String], source: &str) -> Result<(), CompatError> {
        if args.len() < 2 {
            return Err(CompatError::namespace_missing_manifest(source));
        }
        let uri = args[0].clone();
        if !self.map.contains_key(&uri) {
            self.order.push(uri.clone());
        }
        self.map
            .entry(uri)
            .or_default()
            .extend(args[1..].iter().cloned());
        Ok(())
    }

    /// Parse one CLI `-namespace uri,manifest[,manifest...]` value
    /// (comma-separated, whitespace-trimmed) into `(uri, manifests)`.
    /// A bare value with no comma is `NamespaceMissingManifest`.
    pub fn parse_cli_value(
        value: &str,
        source: &str,
    ) -> Result<(String, Vec<String>), CompatError> {
        let parts: Vec<String> = value
            .split(',')
            .map(|p| p.trim().to_string())
            .filter(|p| !p.is_empty())
            .collect();
        if parts.len() < 2 {
            return Err(CompatError::namespace_missing_manifest(source));
        }
        Ok((parts[0].clone(), parts[1..].to_vec()))
    }

    pub fn manifests_for(&self, uri: &str) -> Option<&[String]> {
        self.map.get(uri).map(Vec::as_slice)
    }

    /// `(uri, manifests)` in first-seen order.
    pub fn iter(&self) -> impl Iterator<Item = (&String, &Vec<String>)> {
        self.order
            .iter()
            .filter_map(|uri| self.map.get(uri).map(|m| (uri, m)))
    }

    #[must_use]
    pub fn uri_count(&self) -> usize {
        self.order.len()
    }

    pub fn manifest_count(&self) -> usize {
        self.map.values().map(Vec::len).sum()
    }
}

// ---------------------------------------------------------------------------
// FRM: frames.frame label-first + toColon.
// ---------------------------------------------------------------------------

/// `NameFormatter.toColon`: last `.` becomes `:`; already-colon-form and
/// top-level names pass through. (Mirrors `flex-swc::names::to_colon`;
/// duplicated here so `flex-config` stays dependency-free.)
#[must_use]
pub fn to_colon(name: &str) -> String {
    if let Some(i) = name.rfind(':')
        && name.rfind('.').is_none_or(|d| d < i)
    {
        return name.to_string();
    }
    match name.rfind('.') {
        Some(i) if i > 0 => format!("{}:{}", &name[..i], &name[i + 1..]),
        _ => name.to_string(),
    }
}

/// Parse one `frames.frame` argument list: `args[0]` is the label, the rest
/// are class names normalized via [`to_colon`]. Fewer than 2 args is
/// `BadFrameParameters` (mirrors `FramesConfiguration.cfgFrame`).
pub fn parse_frame_args(
    args: &[String],
    source: &str,
) -> Result<(String, Vec<String>), CompatError> {
    if args.len() < 2 {
        return Err(CompatError::bad_frame_parameters(source));
    }
    let label = args[0].clone();
    let classes = args[1..].iter().map(|c| to_colon(c)).collect();
    Ok((label, classes))
}

// ---------------------------------------------------------------------------
// +flexlib layering.
// ---------------------------------------------------------------------------

/// Resolve the flexlib token: `--flexlib` > `$FLEX_HOME/frameworks` > `"."`
/// (mirrors `Mxmlc.processConfiguration`; the launcher passes
/// `+flexlib=$FLEX_HOME/frameworks`, so a raw `FLEX_HOME` gains the
/// `frameworks` segment while an explicit `--flexlib` names it directly).
#[must_use]
pub fn resolve_flexlib(cli: Option<&str>, flex_home_env: Option<&str>) -> String {
    if let Some(cli) = cli {
        return cli.to_string();
    }
    if let Some(home) = flex_home_env {
        return format!("{home}/frameworks");
    }
    ".".to_string()
}

/// Default configname (`flex`) when `-configname` is absent.
#[must_use]
pub fn default_configname() -> String {
    "flex".to_string()
}

/// Default config path: `${flexlib}/${configname}-config.xml`.
#[must_use]
pub fn default_config_path(flexlib: &str, configname: &str) -> String {
    format!("{flexlib}/{configname}-config.xml")
}

/// `true` for `+key=value` append-style args (notably `+flexlib`): the value
/// appends to the token instead of replacing it, and must not re-expand
/// already-expanded file-pass paths on the second CLI parse.
#[must_use]
pub fn is_append_arg(arg: &str) -> bool {
    arg.starts_with('+')
}

/// Expand `${flexlib}` / `${configname}` / `${framework}` tokens in one
/// config-file path element (file pass; the CLI pass uses paths verbatim
/// against CWD, like `ConfigurationPathResolver`).
#[must_use]
pub fn expand_config_token(text: &str, flexlib: &str, configname: &str, framework: &str) -> String {
    text.replace("${flexlib}", flexlib)
        .replace("${configname}", configname)
        .replace("${framework}", framework)
}

// ---------------------------------------------------------------------------
// Theme + movie defaults (DefaultsConfigurator + shipped flex-config.xml).
// ---------------------------------------------------------------------------

/// Default framework name (`halo`).
pub const DEFAULT_FRAMEWORK: &str = "halo";
/// Default theme, as written in `flex-config.xml` (flexlib-relative).
pub const DEFAULT_THEME: &str = "themes/Spark/spark.css";
/// Default background color.
pub const DEFAULT_BACKGROUND_COLOR: &str = "0xFFFFFF";
/// Default frame rate.
pub const DEFAULT_FRAME_RATE: &str = "24";
/// Default stage size (width, height).
pub const DEFAULT_SIZE: (&str, &str) = ("500", "375");
/// Default script limits (max-recursion-depth, max-execution-time).
pub const DEFAULT_SCRIPT_LIMITS: (&str, &str) = ("1000", "60");
/// Default `use-network`.
pub const DEFAULT_USE_NETWORK: bool = true;

/// Default theme path for a flexlib root.
#[must_use]
pub fn default_theme_for(flexlib: &str) -> String {
    format!("{flexlib}/{DEFAULT_THEME}")
}

// ---------------------------------------------------------------------------
// .properties resource bundles: thin trait boundary for flex-compiler-core.
// ---------------------------------------------------------------------------
//
// NOTE FOR THE OWNER OF `flex-compiler-core`: the driver `I18n`
// (`CompilerSlot::I18n`) sub-compiler slot is yours. This trait is the thin
// boundary the CLI stages against — implement it with the real `ResourceBundlePath`
// + `I18nUtils` wiring (`getGeneratedResourceModule`,
// `codegenCompiledResourceBundleInfo`) and call
// `stage_properties_bundles` (in `mxmlc-cli/src/staging.rs`) for the
// directory side. `flex-config` will never stage bundles as compilation
// roots itself.

/// Minimal `.properties` bundle provider boundary (directory side only).
pub trait I18nBundleProvider {
    /// `(namespace, local)` bundle file for `locale`, as
    /// `(swc-or-dir location, file path)`; `None` when absent.
    fn bundle_for(&self, namespace: &str, local: &str, locale: &str) -> Option<(String, String)>;
}

/// No-op provider (hermetic runs without locale dirs).
#[derive(Debug, Clone, Copy, Default)]
pub struct NoI18n;

impl I18nBundleProvider for NoI18n {
    fn bundle_for(
        &self,
        _namespace: &str,
        _local: &str,
        _locale: &str,
    ) -> Option<(String, String)> {
        None
    }
}

/// Parse one `.properties` file into `(key, value)` pairs (thin port of
/// `flash.localization.XLR` handling needed for staging: `#`/`!` comments,
/// line continuations with trailing `\`, `\uXXXX`/`\t`/`\n` escapes,
/// `=`/`:`/whitespace separators, first-separator wins).
#[must_use]
pub fn parse_properties(text: &str) -> Vec<(String, String)> {
    let mut logical: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut in_continuation = false;
    for raw in text.lines() {
        let line = raw.trim_start();
        if !in_continuation && (line.is_empty() || line.starts_with('#') || line.starts_with('!')) {
            continue;
        }
        // Count trailing backslashes: odd = continuation.
        let mut backslashes = 0;
        for c in raw.chars().rev() {
            if c == '\\' {
                backslashes += 1;
            } else {
                break;
            }
        }
        let continues = backslashes % 2 == 1;
        let mut segment = raw.to_string();
        if continues {
            segment.truncate(segment.len() - 1);
        }
        if in_continuation {
            current.push_str(segment.trim_start());
        } else {
            current = segment;
        }
        if continues {
            in_continuation = true;
        } else {
            logical.push(std::mem::take(&mut current));
            in_continuation = false;
        }
    }
    if !current.is_empty() {
        logical.push(current);
    }
    logical
        .into_iter()
        .filter_map(|line| parse::split_property_line(&line))
        .collect()
}
