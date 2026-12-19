//! `asdoc` command-line parsing (the covered configuration-variable
//! set, `ASDocConfiguration.java` + inherited tool/compiler vars).
//!
//! Java's `CommandLineConfigurator` accepts `-name=value` /
//! `--name=value` (and `+=` for list variables); only the variables
//! the asdoc pipeline reads are modelled — unknown names are
//! reported like the reference (`command line: Error: unknown
//! configuration variable`). Parsing itself is `clap` derive (see
//! `clap_args`): single-dash Java spellings are rewritten first via
//! the shared `flex_config::normalize` (as in `compc-cli`), and
//! boolean flags use `require_equals` (a boolean never consumes a
//! space-separated value, `CommandLineConfigurator.java:219-223`).
//! Setter/validate-time checks live in [`crate::asdoc::validate`].

/// Parsed `asdoc` invocation.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "boolean configuration variables (keep-xml/skip-xsl/version/…) are independent Java toggles"
)]
pub struct AsdocArgs {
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
    /// `-version` present (any boolean value triggers, as in
    /// `Mxmlc.processConfiguration`'s `getVar("version") != null`).
    pub version: bool,
    /// `-help` keyword values (empty when the flag was value-less;
    /// see [`crate::asdoc::help`]).
    pub help_keywords: Vec<String>,
    /// Whether `-help` was given at all (the reference trigger is
    /// `getVar("help") != null`, `Mxmlc.java:754`).
    pub help_present: bool,
}

impl AsdocArgs {
    /// Parse argv (without the program name).
    pub fn parse(raw: &[String]) -> Result<Self, ParseError> {
        use clap::Parser as _;

        let argv = std::iter::once("asdoc".to_string())
            .chain(crate::asdoc::clap_args::normalize_java_flags(raw));
        crate::asdoc::clap_args::ClapArgs::try_parse_from(argv)
            .map(crate::asdoc::clap_args::ClapArgs::into_asdoc)
            .map_err(|error| parse_error(&error))
    }

    /// Output directory (default `asdoc-output`).
    #[must_use]
    pub fn output_dir(&self) -> &str {
        self.output.as_deref().unwrap_or("asdoc-output")
    }

    /// Whether the `-help` trigger fired: any `-help` occurrence
    /// (including value-less). The keyword list is
    /// [`Self::help_keywords`] (dash-stripped, deduped at use).
    #[must_use]
    pub fn help(&self) -> bool {
        self.help_present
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

/// Append a comma-list variable's pieces, trimming blanks.
pub(crate) fn push_list(target: &mut Vec<String>, value: &str) {
    for piece in value.split(',') {
        let piece = piece.trim();
        if !piece.is_empty() {
            target.push(piece.to_string());
        }
    }
}

/// Append a path-list variable's pieces: Java splits path vars on
/// `,` and `File.pathSeparatorChar` (`:` on Unix,
/// `CommandLineConfigurator.java:186-192`), trimming pieces.
pub(crate) fn push_path_list(target: &mut Vec<String>, value: &str) {
    for piece in value.split([',', ':']) {
        let piece = piece.trim();
        if !piece.is_empty() {
            target.push(piece.to_string());
        }
    }
}

/// Map a clap failure to the reference-shaped [`ParseError`] line
/// (same shapes as `compc-cli`).
fn parse_error(error: &clap::Error) -> ParseError {
    let msg = error.render().to_string();
    if msg.contains("cannot be used multiple times")
        && let Some(var) = extract_dup_var(&msg)
    {
        return ParseError::new(&format!(
            "command line: Error: configuration variable '{var}' must only be set once"
        ));
    }
    if msg.contains("a value is required for")
        && let Some(var) = extract_required_var(&msg)
    {
        return ParseError::new(&format!(
            "command line: Error: configuration variable '{var}' expected 1 argument(s), got 0"
        ));
    }
    if msg.contains("invalid value")
        && let Some((value, var)) = extract_invalid_value(&msg)
    {
        return ParseError::new(&format!(
            "command line: Error: invalid value '{value}' for configuration variable '{var}'"
        ));
    }
    // Bare positional tokens: asdoc has no default variable
    // (`ASDoc.java:86` passes "no-default-arg"), so they surface as
    // unknown configuration variables.
    if let Some(var) = extract_positional_var(&msg) {
        return ParseError::new(&format!(
            "command line: Error: unknown configuration variable '{var}'"
        ));
    }
    let var = extract_unknown_var(&msg).unwrap_or_else(|| "?".to_string());
    ParseError::new(&format!(
        "command line: Error: unknown configuration variable '{var}'"
    ))
}

/// Parse failure carrying the reference-shaped stderr line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    /// Full stderr body is the line plus the help suffix.
    pub line: String,
}

impl ParseError {
    fn new(body: &str) -> Self {
        Self {
            line: format!("{body}\n{}", crate::asdoc::help::HELP_SUFFIX),
        }
    }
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

fn extract_unknown_var(msg: &str) -> Option<String> {
    for line in msg.lines() {
        if line.contains("unexpected argument")
            && let Some(spec) = quoted_after(line, "unexpected argument")
        {
            let name = bare_var(&spec);
            if !name.is_empty() && name != "asdoc" {
                return Some(name);
            }
        }
    }
    None
}

fn extract_positional_var(msg: &str) -> Option<String> {
    // Clap renders a rejected positional as `unexpected argument 'x'`
    // too; distinguish it by the usage tail when no dashes are present.
    let var = extract_unknown_var(msg)?;
    if var.starts_with('-') || msg.contains("--") && var.contains('-') {
        return None;
    }
    if msg
        .lines()
        .any(|line| line.contains("unexpected argument") && !line.contains("'-"))
    {
        return Some(var);
    }
    None
}

fn extract_dup_var(msg: &str) -> Option<String> {
    for line in msg.lines() {
        if line.contains("cannot be used multiple times")
            && let Some(spec) = quoted_after(line, "the argument")
        {
            return Some(bare_var(&spec));
        }
        if line.contains("cannot be used multiple times")
            && let Some(spec) = quoted_after(line, "argument")
        {
            return Some(bare_var(&spec));
        }
    }
    None
}

fn extract_required_var(msg: &str) -> Option<String> {
    for line in msg.lines() {
        if line.contains("a value is required for")
            && let Some(spec) = quoted_after(line, "a value is required for")
        {
            return Some(bare_var(&spec));
        }
    }
    None
}

fn extract_invalid_value(msg: &str) -> Option<(String, String)> {
    for line in msg.lines() {
        if line.contains("invalid value")
            && let Some(value) = quoted_after(line, "invalid value")
        {
            let var =
                quoted_after(line, "for").map_or_else(|| "?".to_string(), |spec| bare_var(&spec));
            return Some((value, var));
        }
    }
    None
}
