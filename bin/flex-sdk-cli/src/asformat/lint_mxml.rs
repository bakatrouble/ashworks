//! MXML linting (FLEX-21 follow-up 7): Royale's two MXML
//! tag rules over the roxmltree DOM (the same parse gate
//! and lowering layer as `format_mxml`).
//!
//! Semantics mirror `MXMLEmptyAttributeRule` and
//! `MXMLIDRule` (`develop`), including their use of the
//! attribute's *raw* (undecoded) value:
//!
//! - `mxml-empty-attr`: every attribute whose raw value
//!   trims empty (Java `trim()`: only chars `<= U+0020`)
//!   fires once, at the attribute name. `&#x20;` (raw text
//!   non-empty) passes, exactly as in Royale.
//! - `mxml-id`: an unqualified `id` attribute whose raw
//!   value does not match `^[a-z][a-zA-Z0-9]*$` fires at
//!   the attribute name. It is a pattern rule, not a
//!   duplicate check.
//!
//! Representations: roxmltree separates namespace
//! declarations from `attributes()`, so `xmlns`/`xmlns:*`
//! never reach these checks (conservative where Royale's
//! attribute list is undecided) — pinned in tests. Raw
//! values are re-sliced from the source after the
//! attribute's `range_qname` (roxmltree only exposes the
//! decoded value). Suppression directives do not apply
//! to the tag rules: Royale's `MXMLLinter` runs tag
//! visitors outside its `@linter:off` token loop, so
//! these rules are never suppressed (pinned in tests).
//! Stricter-than-Royale gate: roxmltree refuses undeclared
//! prefixes/non-XML entities wholesale (parse diagnostic).
//!
//! `<fx:Script>` contents (FU9/10): Royale's `MXMLLinter`
//! wraps script texts in a synthesized AS file
//! (`package{public class <file> extends <root>{...}}`,
//! `@linter:off`/`on` markers per script) delegated to
//! `ASLinter`. The port mirrors that per block: the
//! wrapper class name is the file-name stem verbatim
//! when a file name is known (FU11, as in Royale), else
//! the sanitized root short name (port fallback), and
//! findings remap to exact `.mxml`
//! offsets; in-script directives are honored. Forms with
//! exact maps lint: plain text, CDATA, entity-escaped
//! text (FU10 per-byte decoded→source map; a diagnostic
//! on a decoded char lands on its entity's source start,
//! one past it past the entity). Comment/PI/element
//! children are pure gaps (FU13, Royale direct-text
//! concatenation); AS-parse-failing blocks emit one
//! mapped parse-error diagnostic and siblings still
//! lint (FU12; header/footer failures once per file at
//! the first block's open-tag end, FU14; Royale reports
//! all tokenization problems and still runs rules on
//! the recovered AST — retained divergence).

use crate::asformat::lint::{Diagnostic, LintOptions, ParseFailure, RuleId};
use asc_frontend::lexer::Span;
use roxmltree::Document;

/// `MXMLIDRule.DEFAULT_NAME_PATTERN`.
pub(crate) const MXML_ID_PATTERN: &str = "^[a-z][a-zA-Z0-9]*$";

/// Lint one MXML document with the MXML tag rules. Fails
/// with a parse diagnostic (never partial findings) when
/// the input is not well-formed XML — the same refusal
/// discipline as `format_mxml`. Script-block wrappers
/// fall back to the root-derived class name (see
/// `lint_mxml_source_named`).
pub fn lint_mxml_source(src: &str, opts: &LintOptions) -> Result<Vec<Diagnostic>, ParseFailure> {
    lint_mxml_source_named(src, opts, None)
}

/// As `lint_mxml_source`, with the file name Royale's
/// `MXMLLinter` derives its synthesized wrapper class
/// name from (verbatim stem before the first `.`, plus
/// `extends <root short name>` — no sanitization, as in
/// Royale). `None` (no known file) uses the port's
/// fallback: sanitized root short name, no `extends`
/// (Royale's API requires a path; no reference fallback).
pub fn lint_mxml_source_named(
    src: &str,
    opts: &LintOptions,
    file_name: Option<&str>,
) -> Result<Vec<Diagnostic>, ParseFailure> {
    let doc = Document::parse(src).map_err(|err| {
        let pos = err.pos();
        let offset = offset_at(src, pos.row, pos.col);
        ParseFailure {
            offset,
            line: pos.row,
            column: pos.col,
            message: format!("XML parse refused: {err}"),
        }
    })?;
    let mut out = Vec::new();
    for node in doc.descendants() {
        if !node.is_element() {
            continue;
        }
        for attr in node.attributes() {
            let Some(raw) = raw_value(src, attr.range_qname().end) else {
                continue;
            };
            let span = span_at(src, attr.range_qname().start, attr.range_qname().len());
            if is_java_trim_empty(raw) && opts.is_enabled(RuleId::MxmlEmptyAttr) {
                out.push(Diagnostic::at(
                    RuleId::MxmlEmptyAttr,
                    span,
                    format!(
                        "MXML attribute '{}' value is empty",
                        &src[attr.range_qname()]
                    ),
                ));
            }
            if attr.namespace().is_none()
                && attr.name() == "id"
                && !matches_id(raw)
                && opts.is_enabled(RuleId::MxmlId)
            {
                out.push(Diagnostic::at(
                    RuleId::MxmlId,
                    span,
                    format!("MXML id '{raw}' does not match the pattern '{MXML_ID_PATTERN}'"),
                ));
            }
        }
    }
    crate::asformat::lint_scripts::lint_scripts(&doc, src, opts, &mut out, file_name);
    out.sort_by(|a, b| {
        a.offset
            .cmp(&b.offset)
            .then_with(|| a.line.cmp(&b.line))
            .then_with(|| a.column.cmp(&b.column))
            .then_with(|| a.rule_name().cmp(b.rule_name()))
            .then_with(|| a.message.cmp(&b.message))
    });
    Ok(out)
}

/// XML local name → safe class identifier (the wrapper
/// class name bound: no file name reaches this API).
pub(crate) fn sanitize_class_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.is_empty() || cleaned.starts_with(|c: char| c.is_ascii_digit()) {
        format!("_{cleaned}")
    } else {
        cleaned
    }
}

/// The raw (still entity-encoded) attribute value slice:
/// after the qualified name, skip whitespace, `=`,
/// whitespace, and the opening quote, then take everything
/// up to the matching quote. `None` when the shape is not
/// the expected `name = "value"` (conservative skip; a
/// successful roxmltree parse always has this shape).
fn raw_value(src: &str, after_qname: usize) -> Option<&str> {
    let rest = src.get(after_qname..)?.trim_start();
    let rest = rest.strip_prefix('=')?.trim_start();
    let quote = rest.chars().next()?;
    if quote != '"' && quote != '\'' {
        return None;
    }
    let inner = &rest[quote.len_utf8()..];
    let end = inner.find(quote)?;
    Some(&inner[..end])
}

/// Java `String.trim()` emptiness: every char `<= U+0020`
/// (Rust's Unicode `trim` would also strip e.g. NBSP,
/// which Java's does not).
fn is_java_trim_empty(raw: &str) -> bool {
    raw.chars().all(|c| (c as u32) <= 0x20)
}

/// `^[a-z][a-zA-Z0-9]*$` over the raw value (same
/// hand-rolled ASCII test as the AS naming rules).
fn matches_id(raw: &str) -> bool {
    let mut chars = raw.chars();
    matches!(chars.next(), Some(c) if c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_alphanumeric())
}

pub(crate) fn span_at(src: &str, offset: usize, len: usize) -> Span {
    let line_start = src[..offset].rfind('\n').map_or(0, |at| at + 1);
    let line = u32::try_from(src[..offset].matches('\n').count() + 1).unwrap_or(u32::MAX);
    let column = u32::try_from(offset - line_start + 1).unwrap_or(u32::MAX);
    Span {
        offset,
        len,
        line,
        column,
    }
}

fn offset_at(src: &str, line: u32, col: u32) -> usize {
    let mut line_start = 0usize;
    for (current_line, (at, _)) in (1u32..).zip(src.match_indices('\n')) {
        if current_line >= line {
            break;
        }
        line_start = at + 1;
    }
    (line_start + usize::try_from(col.saturating_sub(1)).unwrap_or(usize::MAX)).min(src.len())
}
