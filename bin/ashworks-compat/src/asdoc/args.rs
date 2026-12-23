//! Legacy `asdoc` argv grammar: clap parsing
//! over normalized Java spellings into the library's
//! typed config (`ash_asdoc::args::AsdocConfig`), plus the
//! `-version`/`-help` presence triggers the reference
//! checks before the pipeline runs.
//!
//! Java's `CommandLineConfigurator` accepts `-name=value` /
//! `--name=value` (and `+=` for list variables); only the
//! variables the asdoc pipeline reads are modelled —
//! unknown names are reported like the reference
//! (`command line: Error: unknown configuration variable`).
//! Parsing itself is `clap` derive (see [`super::java_flags`]):
//! single-dash Java spellings are rewritten first via the
//! shared `ash_config::normalize` (as in `compc`), and
//! boolean flags use `require_equals` (a boolean never
//! consumes a space-separated value,
//! `CommandLineConfigurator.java:219-223`).

/// A parsed invocation: the library config plus the two
/// argv-presence triggers handled by the adapter's `run`.
use crate::asdoc::help::HELP_SUFFIX;
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedInvocation {
    /// Typed configuration for `ash_asdoc::generate`.
    pub config: ash_asdoc::args::AsdocConfig,
    /// `-version` present (any boolean value triggers, as in
    /// `Mxmlc.processConfiguration`'s `getVar("version") != null`).
    pub version: bool,
    /// `-help` keyword values (empty when the flag was
    /// value-less; see [`super::help`]).
    pub help_keywords: Vec<String>,
    /// Whether `-help` was given at all (the reference
    /// trigger is `getVar("help") != null`, `Mxmlc.java:754`).
    pub help_present: bool,
}

/// Parse argv (without the program name) into the library
/// config plus the version/help triggers.
pub fn parse(raw: &[String]) -> Result<ParsedInvocation, ParseError> {
    use clap::Parser as _;

    let argv =
        std::iter::once("asdoc".to_string()).chain(super::java_flags::normalize_java_flags(raw));
    let (config, version, help) = super::java_flags::ClapArgs::try_parse_from(argv)
        .map(super::java_flags::ClapArgs::into_asdoc)
        .map_err(|error| parse_error(&error))?;
    Ok(ParsedInvocation {
        config,
        version,
        help_present: help.is_some(),
        help_keywords: help.unwrap_or_default(),
    })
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
/// (same shapes as `compc`).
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
            line: format!("{body}\n{HELP_SUFFIX}"),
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
