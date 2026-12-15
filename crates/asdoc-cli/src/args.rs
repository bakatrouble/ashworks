//! `asdoc` command-line parsing (the covered configuration-variable
//! set, `ASDocConfiguration.java`).
//!
//! Java's `CommandLineConfigurator` accepts `-name=value` /
//! `--name=value` (and `+=` for list variables); only the variables
//! the asdoc pipeline reads are modelled — unknown names are reported
//! like the reference (`command line: Error: unknown configuration
//! variable`). Parsing itself is `clap` derive (see `clap_args`):
//! single-dash Java spellings are rewritten first (as in `compc-cli`),
//! and boolean flags use `require_equals` (a boolean never consumes a
//! space-separated value, `CommandLineConfigurator.java:219-223`).

/// Parsed `asdoc` invocation.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "boolean configuration variables (keep-xml/skip-xsl/version/help/…) are independent Java toggles"
)]
pub struct AsdocArgs {
    /// `-doc-sources` (alias `-ds`): directories/files of `.as`/`.mxml`.
    pub doc_sources: Vec<String>,
    /// `-doc-classes` (alias `-dc`): keep-list of dotted class names.
    /// With `-source-path` roots it selects types from those sources;
    /// SWC/library input is not supported (deferred).
    pub doc_classes: Vec<String>,
    /// `-doc-namespaces` (alias `-dn`): keep-list of package names.
    pub doc_namespaces: Vec<String>,
    /// `-output` (alias `-o`); default `asdoc-output` in the cwd
    /// (the reference defaults under `{flexlib}`, unavailable here
    /// without a framework tree).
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
    /// `-keep-xml`: accepted; XML is always kept by this tool.
    pub keep_xml: bool,
    /// `-skip-xsl`: emit only the machine-readable model, no HTML
    /// (`ASDoc.java:115-124`).
    pub skip_xsl: bool,
    /// `-source-path` / `-compiler.source-path` roots searched when
    /// `-doc-classes`/`-doc-namespaces` select without doc-sources.
    pub source_path: Vec<String>,
    /// Accepted and ignored (template/XSL rendering deferred):
    /// `-templates-path`, `-examples-path`, `-package-description-file`,
    /// `-left-frameset-width`, `-load-config`, `-flexlib`, `-configname`.
    pub templates_path: Option<String>,
    pub examples_path: Option<String>,
    pub package_description_file: Option<String>,
    pub left_frameset_width: Option<String>,
    pub load_config: Vec<String>,
    pub flexlib: Option<String>,
    pub configname: Option<String>,
    pub version: bool,
    pub help: bool,
}

impl AsdocArgs {
    /// Parse argv (without the program name).
    pub fn parse(raw: &[String]) -> Result<Self, ParseError> {
        use clap::Parser as _;

        let argv = std::iter::once("asdoc-cli".to_string())
            .chain(crate::clap_args::normalize_java_flags(raw));
        crate::clap_args::ClapArgs::try_parse_from(argv)
            .map(crate::clap_args::ClapArgs::into_asdoc)
            .map_err(|error| parse_error(&error))
    }

    /// Output directory (default `asdoc-output`).
    #[must_use]
    pub fn output_dir(&self) -> &str {
        self.output.as_deref().unwrap_or("asdoc-output")
    }

    /// Reference validation (`ASDocConfiguration.validate`,
    /// `ASDocConfiguration.java:97-105`): an input set is required,
    /// and `exclude-dependencies` cannot combine with doc-sources.
    /// Returns the reference error line (without the help suffix).
    #[must_use]
    pub fn validation_error(&self) -> Option<String> {
        if self.doc_sources.is_empty()
            && self.doc_classes.is_empty()
            && self.doc_namespaces.is_empty()
        {
            return Some(
                "Error: must specify doc-sources, doc-classes, or doc-namespaces.".to_string(),
            );
        }
        if !self.doc_sources.is_empty() && self.exclude_dependencies {
            return Some(
                "Error: exclude-dependencies can not be used with doc-sources.".to_string(),
            );
        }
        None
    }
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
            line: format!("{body}\n{}", crate::help::HELP_SUFFIX),
        }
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
            if !name.is_empty() && name != "asdoc-cli" {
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
