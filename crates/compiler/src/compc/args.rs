//! `compc` command-line parsing (the covered configuration-variable set).
//!
//! Java's `CommandLineConfigurator` accepts `-name=value` / `--name=value`
//! (and `+=` for list variables); a value-less option either has a boolean
//! default or consumes the next token. Only the variables the compc
//! pipeline reads are modelled here — unknown names are reported like the
//! reference (`command line: Error: unknown configuration variable`).
//!
//! Path-valued lists are kept verbatim (relative paths resolve against the
//! invocation directory, as in Java). `-include-file` and namespace entries
//! carry a comma pair, so they are *not* split at parse time.
//!
//! Parsing itself is the `FlexConfig` derive surface (see the
//! `config_args` module, composing the shared `flex-config`
//! definitions): single-dash Java spellings are rewritten first
//! (the `compc` long-flag table below via
//! `ash_config::normalize::normalize_with_flags`, as in
//! `mxmlc`), and clap failures are mapped back to the
//! reference-shaped `ParseError` line. Boolean flags use
//! `require_equals`, mirroring the reference rule that a boolean
//! never consumes a space-separated value
//! (`CommandLineConfigurator.java:219-223`).

/// Long flags the Java launcher spells with one dash (`compc`
/// table; differs from the `mxmlc` table in
/// `ash_config::normalize::JAVA_LONG_FLAGS` — e.g. `directory`,
/// `include-*`, `size-report`, `compute-digest`,
/// `verbose-stacktraces` here, `project`/`swf-version` there).
/// Verbatim from the former hand-written `clap_args` copy.
use ash_prelink::diag::DiagnosticBlock;
use ash_resolve::{ReportedCode, ReportedSeverity};

use crate::compc::arg_defs::ClapArgs;
use crate::compc::help::HELP_SUFFIX;
const JAVA_LONG_FLAGS: &[&str] = &[
    "version",
    "help",
    "load-config",
    "flexlib",
    "configname",
    "output",
    "directory",
    "include-classes",
    "include-sources",
    "include-namespaces",
    "include-resource-bundles",
    "include-file",
    "include-libraries",
    "compiler.include-libraries",
    "compiler.external-library-path",
    "external-library-path",
    "compiler.library-path",
    "library-path",
    "compiler.namespaces.namespace",
    "namespace",
    "source-path",
    "compiler.source-path",
    "link-report",
    "size-report",
    "diagnostics-format",
    "diagnostics-output",
    "target-player",
    "locale",
    "compiler.locale",
    "keep-as3-metadata",
    "compiler.keep-as3-metadata",
    "compute-digest",
    "debug",
    "compiler.debug",
    "omit-trace-statements",
    "compiler.omit-trace-statements",
    "benchmark",
    "benchmark-compiler-details",
    "strict",
    "allow-source-path-overlap",
    "compiler.allow-source-path-overlap",
    "verbose-stacktraces",
    // Port-only (same spelling as `mxmlc`; not in the Java table,
    // listed so the single-dash spelling normalizes explicitly).
    "incremental-cache-dir",
    "watch",
    "check",
    // Port-only, like the shared `diagnostics-*` extensions
    // above; mirrors `mxmlc`'s `-jobs` (whose spelling the
    // multi-char rule in `normalize_with_flags` would reach
    // regardless — listed here for completeness).
    "jobs",
];

/// Parsed `compc` invocation.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct CompcInvocation {
    pub output: Option<String>,
    pub directory: bool,
    /// `-include-classes` (dotted class names, comma lists kept raw).
    pub include_classes: Vec<String>,
    /// `-include-sources` (directories of `.as`/`.mxml` sources).
    pub include_sources: Vec<String>,
    /// `-include-namespaces` (namespace URIs).
    pub include_namespaces: Vec<String>,
    /// `-include-resource-bundles` (bundle names).
    pub include_resource_bundles: Vec<String>,
    /// `-include-file` (`zipName,sourcePath` pairs, raw).
    pub include_files: Vec<String>,
    /// `-compiler.include-libraries` (SWCs linked into the output).
    pub include_libraries: Vec<String>,
    /// `-compiler.external-library-path` (SWCs resolved but not linked).
    pub external_library_path: Vec<String>,
    /// `-compiler.library-path` (SWCs resolved and normally linked).
    pub library_path: Vec<String>,
    /// `-compiler.namespaces.namespace` (`uri,manifest` pairs, raw).
    pub namespaces: Vec<String>,
    /// `-source-path` / `-compiler.source-path` entries.
    pub source_path: Vec<String>,
    pub link_report: Option<String>,
    pub size_report: Option<String>,
    pub target_player: Option<String>,
    /// `-locale` (comma lists kept raw).
    pub locale: Vec<String>,
    /// `compiler.locale` occurrences scanned from the raw argv
    /// (`ash_config::normalize::scan_locale_occurrences`): argv
    /// interleave and `+=` append flags the parsed field loses.
    /// Empty for hand-built `CompcArgs` (fall back to `locale`).
    pub locale_scan: Vec<ash_config::LocaleOccurrence>,
    /// `-compiler.keep-as3-metadata` (names kept in bytecode/catalog).
    pub keep_as3_metadata: Vec<String>,
    /// `-compute-digest` (catalog `<digests>`; the reference default is on).
    pub compute_digest: Option<bool>,
    /// `-compiler.debug` (compc default on: `DefaultsConfigurator
    /// .loadCompcDefaults`); `None` leaves the config layers to decide.
    pub debug: Option<bool>,
    /// `-compiler.omit-trace-statements` (reference default on);
    /// `None` leaves the config layers to decide.
    pub omit_trace_statements: Option<bool>,
    /// `-compiler.allow-source-path-overlap`; `None` leaves the
    /// config layers to decide (Java field default false).
    pub allow_source_path_overlap: Option<bool>,
    /// Port-only `-jobs[=<n>]` worker count (raw; `None` = serial).
    /// See `crate::compc::jobs_flag` for the semantics.
    pub jobs: Option<String>,
    /// `-benchmark` raw toggle text (covered-set tolerant shape; see
    /// `config_args::toggles::Toggles::benchmark`).
    pub benchmark: Option<String>,
    /// `-benchmark-compiler-details` raw int text (default 0).
    pub benchmark_compiler_details: Option<String>,
    pub flexlib: Option<String>,
    pub configname: Option<String>,
    pub load_config: Vec<String>,
    /// Structured diagnostics format (`text`/`json`/`sarif`, Rust-port
    /// extension shared with `mxmlc`; `None` means text).
    pub diagnostics_format: Option<String>,
    /// Structured diagnostics destination file (default stdout).
    pub diagnostics_output: Option<String>,
    /// Port-only `--incremental-cache-dir` (same spelling/semantics
    /// as `mxmlc`); `None` disables the per-unit cache.
    pub incremental_cache_dir: Option<String>,
    /// Port-only `--watch` (same spelling/semantics as `mxmlc`):
    /// rebuild the library on input change until interrupted.
    pub watch: Option<bool>,
    /// Port-only `--check` (same spelling/semantics as `mxmlc`):
    /// full diagnostics, no SWC or report writes.
    pub check: Option<bool>,
    pub version: bool,
    pub help: bool,
}

/// Parse failure carrying the reference-shaped stderr line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    /// Full stderr body, including the help suffix.
    pub line: String,
    /// Typed record behind the `command line: Error:` line.
    record: Box<ash_resolve::ReportedRecord>,
}

impl ParseError {
    fn new(message: &str) -> Self {
        let block = DiagnosticBlock::file_line("command line", ReportedSeverity::Error, message)
            .with_code(ReportedCode::Usage);
        Self {
            line: format!("{}\n{HELP_SUFFIX}", block.render()),
            record: Box::new(block.into_record()),
        }
    }

    /// Typed record for this parse failure.
    #[must_use]
    pub(crate) fn record(&self) -> &ash_resolve::ReportedRecord {
        &self.record
    }
}

/// Append a comma-list variable's pieces, trimming blanks.
pub(crate) fn push_list(target: &mut Vec<String>, value: &str) {
    for piece in value.split(',') {
        let piece = piece.trim();
        if !piece.is_empty() {
            target.push(piece.to_string());
        }
    }
}

impl CompcInvocation {
    /// Parse argv (without the program name).
    pub fn parse(raw: &[String]) -> Result<Self, ParseError> {
        use clap::Parser as _;

        let argv = std::iter::once("compc".to_string()).chain(
            ash_config::normalize::normalize_with_flags(raw, JAVA_LONG_FLAGS),
        );
        let scanned = ash_config::normalize::scan_locale_occurrences(raw);
        ClapArgs::try_parse_from(argv)
            .map(|clap| {
                let mut parsed_args = clap.into_compc();
                parsed_args.locale_scan = scanned;
                parsed_args
            })
            .map_err(|error| parse_error(&error))
    }

    /// Effective `--watch` mode (`--watch=false` is a normal compile).
    #[must_use]
    pub fn is_watch_mode(&self) -> bool {
        self.watch.unwrap_or(false)
    }

    /// Effective `--check` mode (`--check=false` is a normal compile).
    #[must_use]
    pub fn is_check_mode(&self) -> bool {
        self.check.unwrap_or(false)
    }

    /// Expanded `-locale` values in argv order (raw expansion;
    /// layer folding lives in `flex-config`).
    #[must_use]
    pub fn cli_locales(&self) -> Vec<String> {
        let mut out = Vec::new();
        for value in &self.locale {
            push_list(&mut out, value);
        }
        out
    }

    /// Locale occurrences for the shared `flex-config` fold: the
    /// raw-argv scan when present (append flags and alias
    /// interleave intact), else plain occurrences from the parsed
    /// field. `None` when no locale flag was given.
    #[must_use]
    pub fn locale_occurrences(&self) -> Option<Vec<ash_config::LocaleOccurrence>> {
        if !self.locale_scan.is_empty() {
            return Some(self.locale_scan.clone());
        }
        let occurrences = ash_config::locale_occurrences_from_raw(&self.locale);
        (!occurrences.is_empty()).then_some(occurrences)
    }
}

/// Map a clap failure to the reference-shaped [`ParseError`] line.
fn parse_error(error: &clap::Error) -> ParseError {
    let msg = error.render().to_string();
    // Duplicate single-set variable: clap reports "cannot be used
    // multiple times"; the reference reports `IllegalMultipleSet`
    // (`ConfigurationBuffer.java:304-307`).
    if msg.contains("cannot be used multiple times")
        && let Some(var) = extract_dup_var(&msg)
    {
        return ParseError::new(&format!(
            "configuration variable '{var}' must only be set once"
        ));
    }
    // Fixed-count variable without its value: `IncorrectArgumentCount`
    // (`ConfigurationException_en.properties:25`).
    if msg.contains("a value is required for")
        && let Some(var) = extract_required_var(&msg)
    {
        return ParseError::new(&format!(
            "configuration variable '{var}' expected 1 argument(s), got 0"
        ));
    }
    // Boolean with a non-`true`/`false` value.
    if msg.contains("invalid value")
        && let Some((value, var)) = extract_invalid_value(&msg)
    {
        return ParseError::new(&format!(
            "invalid value '{value}' for configuration variable '{var}'"
        ));
    }
    let var = extract_unknown_var(&msg).unwrap_or_else(|| "?".to_string());
    ParseError::new(&format!("unknown configuration variable '{var}'"))
}

/// Quoted span after `marker` in a clap error rendering.
fn quoted_after(msg: &str, marker: &str) -> Option<String> {
    let at = msg.find(marker)?;
    let rest = &msg[at..];
    let open = rest.find('\'')?;
    let after = &rest[open + 1..];
    let close = after.find('\'')?;
    Some(after[..close].to_string())
}

/// Bare flag name from a rendered `--flag <value>` / `--flag[=<value>]`.
fn bare_var(spec: &str) -> String {
    let mut name = spec.trim_start_matches('-').to_string();
    if let Some(at) = name.find([' ', '[', '=']) {
        name.truncate(at);
    }
    name
}

/// Pull the unknown flag name out of a clap error (`--foo` → `foo`).
fn extract_unknown_var(msg: &str) -> Option<String> {
    for line in msg.lines() {
        if line.contains("unexpected argument")
            && let Some(spec) = quoted_after(line, "unexpected argument")
        {
            let name = bare_var(&spec);
            if !name.is_empty() && name != "compc" {
                return Some(name);
            }
        }
    }
    None
}

/// Pull the duplicated flag name from clap's `cannot be used multiple
/// times` (`--compiler.debug[=<bool>]` → `compiler.debug`; the quoted
/// flag precedes the marker text in the rendering).
fn extract_dup_var(msg: &str) -> Option<String> {
    for line in msg.lines() {
        if !line.contains("cannot be used multiple times") {
            continue;
        }
        if let Some(open) = line.find('\'')
            && let Some(close) = line[open + 1..].find('\'')
        {
            let name = bare_var(&line[open + 1..open + 1 + close]);
            if !name.is_empty() {
                return Some(name);
            }
        }
        for token in line.split_whitespace() {
            let clean = token.trim_matches(|c| c == '\'' || c == '`');
            if clean.starts_with("--") {
                return Some(bare_var(clean));
            }
        }
    }
    None
}

/// Pull the flag name from `a value is required for '--output <filename>'`.
fn extract_required_var(msg: &str) -> Option<String> {
    quoted_after(msg, "a value is required for").map(|spec| bare_var(&spec))
}

/// Pull `(value, flag)` from `invalid value 'maybe' for '--debug <bool>'`.
fn extract_invalid_value(msg: &str) -> Option<(String, String)> {
    for line in msg.lines() {
        if line.contains("invalid value") {
            let value = quoted_after(line, "invalid value")?;
            let var = quoted_after(line, "for").map(|spec| bare_var(&spec))?;
            return Some((value, var));
        }
    }
    None
}
