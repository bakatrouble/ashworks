//! Batik-fidelity stylesheet validation the tolerant `cssparser` layer
//! cannot produce.
//!
//! Java map: the Batik fork's SAC error positions
//! (`flash.css.StyleParser` + `StyleModule` warning paths) for inputs the
//! reference rejects or warns about: unknown at-rules, misplaced `@import`,
//! `::` pseudo-elements, bad declaration values, unbalanced strings,
//! `@font-face` source problems. The tolerant parser in [`crate::driver`]
//! accepts all of these, so this text scan reproduces the reference
//! diagnostics (line, level, message) from the raw source instead.
//!
//! Only inputs the reference observably rejects (or warns about) are
//! reported; everything else stays silent so valid stylesheets keep their
//! empty stderr.

/// Diagnostic level, mirroring `ILocalizableMessage.ERROR` / `WARNING`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckLevel {
    Error,
    Warning,
}

/// One reference-shaped diagnostic: 1-based `line` (0 and -1 occur, see
/// below), level, and the exact localized message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CssDiag {
    pub line: i32,
    pub level: CheckLevel,
    /// True for SAC parse errors (`logError(path, line, msg)` shape with a
    /// doubled space); false renders the generic single-space shape.
    pub sac: bool,
    pub message: String,
}

/// Validation result: diagnostics plus whether any SAC-level parse error
/// fired (those set `StyleSheet.errorsExist`, which the compilers report
/// as `Error parsing stylesheet`). `unresolved_ns` records a use of an
/// undeclared `prefix|Type` qualifier (reported once at line -1, without
/// the follow-up, after any line offsets are applied).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CssCheck {
    pub diags: Vec<CssDiag>,
    pub parse_error: bool,
    pub unresolved_ns: bool,
}

mod combinator;
mod font;
mod rules;
pub(crate) mod selector;
mod util;
mod value;

pub(crate) use combinator::check_owns_warning;
use rules::{RuleParams, scan_top_rules};
use util::{at_rule_header, strip_comments};

/// Validate a stylesheet. `is_document` is true for MXML `<fx:Style>`
/// (where `PropertyReference` is legal); `stem` is the document class
/// stem (kept for call-site compatibility; no diagnostic names it);
/// the text is the raw style source.
#[must_use]
pub fn check_stylesheet(text: &str, is_document: bool, line_offset: i32, stem: &str) -> CssCheck {
    check_stylesheet_compat(text, is_document, line_offset, stem, false)
}

/// [`check_stylesheet`] with the compatibility selector mode:
/// `warn_bare_pseudo` is true under compatibility < 4.0, where
/// bare pseudo-class conditions are unsupported (legacy Flex 3
/// selector conversion warns for every non-class condition).
#[must_use]
pub fn check_stylesheet_compat(
    text: &str,
    is_document: bool,
    line_offset: i32,
    stem: &str,
    warn_bare_pseudo: bool,
) -> CssCheck {
    let mut out = CssCheck::default();
    let cleaned = strip_comments(text);
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_possible_wrap,
        reason = "stylesheets are far smaller than i32::MAX lines"
    )]
    let eof_line = cleaned.bytes().filter(|&b| b == b'\n').count() as i32 + 1;
    let namespaces = declared_namespaces(&cleaned);
    let params = RuleParams {
        block: &cleaned,
        base: 0,
        file: &cleaned,
        is_document,
        eof_line,
        stem,
        namespaces: &namespaces,
        warn_bare_pseudo,
    };
    scan_top_rules(&mut out, &params);
    if line_offset != 0 {
        for diag in &mut out.diags {
            diag.line += line_offset;
        }
    }
    // An undeclared `prefix|Type` qualifier fails the whole sheet with a
    // single file-level error (line -1: the first source line is the
    // excerpt), never the `Error parsing stylesheet` follow-up.
    if out.unresolved_ns {
        out.diags.insert(
            0,
            CssDiag {
                line: -1,
                level: CheckLevel::Error,
                sac: true,
                message: "Unable to find resource: unresolved.namespace".to_string(),
            },
        );
    }
    out
}

/// Prefixes declared by `@namespace prefix "uri";` anywhere in the sheet
/// (order-independent: a use before the declaration still resolves).
fn declared_namespaces(cleaned: &str) -> Vec<String> {
    let mut out = Vec::new();
    let bytes = cleaned.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'@'
            && let Some((name, _, end)) = at_rule_header(cleaned, i)
        {
            if name == "namespace"
                && let Some(prefix) = namespace_prefix(&cleaned[i..end])
                && !out.contains(&prefix)
            {
                out.push(prefix);
            }
            i = end + 1;
            continue;
        }
        i += 1;
    }
    out
}

/// The declared prefix of one `@namespace` header (`None` for the default
/// namespace, which declares no prefix).
fn namespace_prefix(header: &str) -> Option<String> {
    let rest = header.strip_prefix("@namespace")?;
    let rest = rest
        .strip_prefix(|c: char| c.is_whitespace())
        .unwrap_or(rest);
    let mut rest = rest.trim_start();
    if rest.starts_with('"') || rest.starts_with('\'') {
        return None;
    }
    let mut end = 0;
    while end < rest.len()
        && (rest.as_bytes()[end].is_ascii_alphanumeric()
            || matches!(rest.as_bytes()[end], b'_' | b'-' | b'.' | b'*'))
    {
        end += 1;
    }
    if end == 0 {
        return None;
    }
    rest = &rest[..end];
    if rest == "*" {
        return None;
    }
    Some(rest.to_string())
}
