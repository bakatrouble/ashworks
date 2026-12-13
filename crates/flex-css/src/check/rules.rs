//! Rule-level dispatch (at-rules, nested blocks, style rules).

use super::font::check_font_face;
use super::selector::{check_selector, unresolved_prefix};
use super::util::{at_rule_header, line_of, match_brace, next_content_line, split_declarations};
use super::value::check_value;
use super::{CheckLevel, CssCheck, CssDiag};

/// At-rules Batik dispatches instead of rejecting.
const KNOWN_AT_RULES: &[&str] = &[
    "namespace",
    "media",
    "font-face",
    "import",
    "charset",
    "page",
];

/// Shared scan state: the rule text under inspection (`block`, a slice of
/// the comment-stripped `file` starting at `base`), document mode, the
/// EOF line for value checks, and the declared `@namespace` prefixes.
#[derive(Clone, Copy)]
pub(crate) struct RuleParams<'a> {
    pub(crate) block: &'a str,
    pub(crate) base: usize,
    pub(crate) file: &'a str,
    pub(crate) is_document: bool,
    pub(crate) eof_line: i32,
    /// Document class stem for generated `@font-face` embed names.
    pub(crate) stem: &'a str,
    pub(crate) namespaces: &'a [String],
    /// Legacy (compatibility < 4.0) selector mode: bare pseudo-class
    /// conditions (`:disabledWithPrompt`) are unsupported too.
    pub(crate) warn_bare_pseudo: bool,
}

/// Scan every top-level rule in `params` (the whole stylesheet).
pub(crate) fn scan_top_rules(out: &mut CssCheck, params: &RuleParams<'_>) {
    let bytes = params.block.as_bytes();
    let mut i = 0;
    let mut seen_rule = false;
    while i < bytes.len() {
        // Skip whitespace between top-level rules.
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        if bytes[i] == b'}' {
            i += 1;
            continue;
        }
        if bytes[i] == b'@' {
            i = scan_at_rule(out, params, &mut seen_rule, i);
            continue;
        }
        // Style rule: selector list up to the opening `{`.
        let next = style_rule_body(out, params, i);
        let Some(next) = next else {
            break;
        };
        i = next;
        seen_rule = true;
    }
}

/// Scan one `@` at-rule at `at` (top level); returns the resume offset.
fn scan_at_rule(
    out: &mut CssCheck,
    params: &RuleParams<'_>,
    seen_rule: &mut bool,
    at: usize,
) -> usize {
    let cleaned = params.block;
    let Some((name, terminator, end)) = at_rule_header(cleaned, at) else {
        return at + 1;
    };
    let at_line = line_of(params.file, params.base + at);
    if !KNOWN_AT_RULES.contains(&name.as_str()) {
        *seen_rule = true;
        return unknown_at_rule(out, cleaned, at_line, terminator, end);
    }
    if name == "import" {
        if *seen_rule && terminator.is_some() {
            out.diags.push(CssDiag {
                line: at_line,
                level: CheckLevel::Error,
                sac: true,
                message: "{ expected.".to_string(),
            });
            out.parse_error = true;
        }
        return end + 1;
    }
    if name == "font-face" && terminator == Some(true) {
        check_font_face_block(out, params, end);
        *seen_rule = true;
        return match_brace(cleaned, end).unwrap_or(cleaned.len());
    }
    if terminator == Some(true) {
        let close = match_brace(cleaned, end).unwrap_or(cleaned.len());
        // Validate nested rules (e.g. inside `@media`).
        let inner = RuleParams {
            block: &cleaned[end + 1..close.saturating_sub(1)],
            base: params.base + end + 1,
            ..*params
        };
        check_block_rules(out, &inner);
        *seen_rule = true;
        return close;
    }
    *seen_rule = true;
    end + 1
}

/// Validate one `@font-face` source block (`fontFamily` presence plus
/// per-descriptor value checks).
fn check_font_face_block(out: &mut CssCheck, params: &RuleParams<'_>, end: usize) {
    let cleaned = params.block;
    let close = match_brace(cleaned, end).unwrap_or(cleaned.len());
    let inner = &cleaned[end + 1..close.saturating_sub(1)];
    let decls = split_declarations(inner, params.base + end + 1, params.file);
    check_font_face(out, &decls, params.is_document, params.stem);
    for (line, prop, value) in &decls {
        check_value(out, *line, prop, value, params.is_document, params.eof_line);
    }
}

/// Validate rules nested in an at-rule block (e.g. `@media` contents).
/// Unknown nested at-rules error at their own line (Batik dispatches only
/// style rules inside `@media`).
fn check_block_rules(out: &mut CssCheck, params: &RuleParams<'_>) {
    let bytes = params.block.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        if bytes[i] == b'}' {
            i += 1;
            continue;
        }
        if bytes[i] == b'@' {
            let Some((name, terminator, end)) = at_rule_header(params.block, i) else {
                i += 1;
                continue;
            };
            if !KNOWN_AT_RULES.contains(&name.as_str()) || name == "import" {
                out.diags.push(CssDiag {
                    line: line_of(params.file, params.base + i),
                    level: CheckLevel::Error,
                    sac: true,
                    message: "{ expected.".to_string(),
                });
                out.parse_error = true;
            } else if name == "media" && terminator == Some(true) {
                // Recurse into doubly-nested `@media` the same way.
                let close = match_brace(params.block, end).unwrap_or(bytes.len());
                let inner = RuleParams {
                    block: &params.block[end + 1..close.saturating_sub(1)],
                    base: params.base + end + 1,
                    ..*params
                };
                check_block_rules(out, &inner);
            }
            if terminator == Some(true) {
                i = match_brace(params.block, end).unwrap_or(end + 1);
            } else {
                i = end + 1;
            }
            continue;
        }
        let next = style_rule_body(out, params, i);
        let Some(next) = next else {
            break;
        };
        i = next;
    }
}

/// Handle an unknown top-level at-rule; returns the resume offset.
fn unknown_at_rule(
    out: &mut CssCheck,
    cleaned: &str,
    at_line: i32,
    terminator: Option<bool>,
    end: usize,
) -> usize {
    match terminator {
        Some(true) => {
            out.diags.push(CssDiag {
                line: at_line,
                level: CheckLevel::Error,
                sac: true,
                message: "{ expected.".to_string(),
            });
            out.parse_error = true;
            match_brace(cleaned, end).unwrap_or(end + 1)
        }
        Some(false) => {
            out.diags.push(CssDiag {
                line: next_content_line(cleaned, end + 1),
                level: CheckLevel::Error,
                sac: true,
                message: "{ expected.".to_string(),
            });
            out.parse_error = true;
            end + 1
        }
        // Unterminated at EOF (or closed by `}`): the scanner consumes to
        // the end and the rule is ignored.
        None => end,
    }
}

/// Scan one style rule starting at `from` (selector up to `{`, then the
/// block's declarations). Returns the resume offset, or `None` when no
/// rule opens there. `base` maps block offsets onto `file` lines.
fn style_rule_body(out: &mut CssCheck, params: &RuleParams<'_>, from: usize) -> Option<usize> {
    let bytes = params.block.as_bytes();
    let mut pos = from;
    let mut quote: Option<u8> = None;
    while pos < bytes.len() && bytes[pos] != b'{' && bytes[pos] != b'}' {
        let byte = bytes[pos];
        if let Some(open) = quote {
            if byte == b'\\' {
                pos += 1;
            } else if byte == open {
                quote = None;
            }
        } else if byte == b'"' || byte == b'\'' {
            quote = Some(byte);
        }
        pos += 1;
    }
    if pos >= bytes.len() || bytes[pos] != b'{' {
        return None;
    }
    let selector = params.block[from..pos].trim();
    check_selector(
        out,
        selector,
        line_of(params.file, params.base + pos),
        params.warn_bare_pseudo,
    );
    // An undeclared `prefix|Type` qualifier fails the whole sheet once
    // (`Unable to find resource: unresolved.namespace` at line -1).
    if !out.unresolved_ns && unresolved_prefix(selector, params.namespaces).is_some() {
        out.unresolved_ns = true;
    }
    let close = match_brace(params.block, pos).unwrap_or(bytes.len());
    let inner = &params.block[pos + 1..close.saturating_sub(1)];
    for (line, prop, value) in split_declarations(inner, params.base + pos + 1, params.file) {
        check_value(
            out,
            line,
            &prop,
            &value,
            params.is_document,
            params.eof_line,
        );
    }
    Some(close)
}
