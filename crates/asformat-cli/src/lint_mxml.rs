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
//! One stricter-than-Royale gate: roxmltree refuses
//! documents with undeclared namespace prefixes (and
//! non-XML entities like `&nbsp;`) where Royale's MXML
//! tokenizer is lenient — refused wholesale as a parse
//! diagnostic, never partially linted.
//!
//! `<fx:Script>` contents (FU9): Royale's `MXMLLinter`
//! wraps script texts in a synthesized AS file
//! (`package{public class <file> extends <root>{...}}`
//! with `@linter:off`/`on` markers around each script)
//! and delegates to `ASLinter` with the same rule set.
//! The port mirrors that per block: content is linted in
//! the same synthesized class wrapper (class name = the
//! root element's short name — the API carries no file
//! name, a documented bound affecting only ctor-name
//! detection), findings are remapped to exact `.mxml`
//! byte offsets, and directives inside scripts are
//! honored. Only exactly-mappable content forms lint:
//! plain text whose decoded form equals its source slice
//! and CDATA sections (base offset past `<![CDATA[`) —
//! entity-escaped text, element/comment/PI children skip
//! the block wholesale (pinned). A block whose content
//! fails AS parsing is skipped (other blocks still lint;
//! Royale additionally reports synthesized-file token-
//! ization problems, which the port's all-or-nothing
//! `lint_source` gate cannot reproduce per block).

use crate::lint::{Diagnostic, LintOptions, ParseFailure, RuleId, lint_source};
use asc_frontend::lexer::Span;
use roxmltree::Document;

/// `MXMLIDRule.DEFAULT_NAME_PATTERN`.
pub(crate) const MXML_ID_PATTERN: &str = "^[a-z][a-zA-Z0-9]*$";

/// Lint one MXML document with the MXML tag rules. Fails
/// with a parse diagnostic (never partial findings) when
/// the input is not well-formed XML — the same refusal
/// discipline as `format_mxml`.
pub fn lint_mxml_source(src: &str, opts: &LintOptions) -> Result<Vec<Diagnostic>, ParseFailure> {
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
    lint_scripts(&doc, src, opts, &mut out);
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

/// Royale MXML namespace URIs whose `Script` tags delegate
/// to the AS linter (`IMXMLLanguageConstants`).
const SCRIPT_NAMESPACES: [&str; 3] = [
    "http://www.adobe.com/2006/mxml",
    "http://ns.adobe.com/mxml/2009",
    "http://ns.adobe.com/mxml/2012",
];

/// Lint every `<fx:Script>`-family block's contents as AS
/// (see module docs). Blocks whose content is not exactly
/// mappable, or fails AS parsing, are skipped.
fn lint_scripts(doc: &Document<'_>, src: &str, opts: &LintOptions, out: &mut Vec<Diagnostic>) {
    let class_name = sanitize_class_name(doc.root_element().tag_name().name());
    for node in doc.descendants() {
        if !node.is_element()
            || node.tag_name().name() != "Script"
            || !node
                .tag_name()
                .namespace()
                .is_some_and(|ns| SCRIPT_NAMESPACES.contains(&ns))
        {
            continue;
        }
        let Some(segments) = script_segments(&node, src) else {
            continue;
        };
        let content: String = segments.iter().map(|(text, _)| text.as_str()).collect();
        if content.is_empty() {
            continue;
        }
        let header =
            format!("/* @linter:off */package{{public class {class_name}{{/* @linter:on */\n");
        let synth = format!("{header}{content}/* @linter:off */}}}}");
        let Ok(diags) = lint_source(&synth, opts) else {
            continue;
        };
        let base = header.len();
        for diag in diags {
            if !(base..=base + content.len()).contains(&diag.offset) {
                continue;
            }
            if let Some(rule) = diag.rule
                && let Some(src_off) = map_offset(&segments, base, diag.offset)
            {
                out.push(Diagnostic::at(rule, span_at(src, src_off, 0), diag.message));
            }
        }
    }
}

/// One exactly-mappable content segment: decoded text
/// (equal to its source slice) and its source base offset.
type ScriptSegment = (String, usize);

/// Extract a Script element's content segments by
/// scanning the source slice (roxmltree merges adjacent
/// text/CDATA children into one node whose range covers
/// only the first slice, so child ranges cannot be
/// trusted for offsets). Returns `None` when the content
/// is not exactly mappable: entity references in text
/// (decoded ≠ source), or any markup other than CDATA
/// sections and the closing tag.
fn script_segments(node: &roxmltree::Node<'_, '_>, src: &str) -> Option<Vec<ScriptSegment>> {
    let elem_start = node.range().start;
    let elem = &src[node.range()];
    if elem.trim_end().ends_with("/>") {
        return Some(Vec::new());
    }
    let mut cursor = elem_start + open_tag_end(elem)?;
    let mut segments = Vec::new();
    loop {
        let rest = &src[cursor..];
        if rest.is_empty() {
            return None;
        }
        if let Some(stripped) = rest.strip_prefix("<![CDATA[") {
            let end = stripped.find("]]>")?;
            segments.push((stripped[..end].to_string(), cursor + "<![CDATA[".len()));
            cursor += "<![CDATA[".len() + end + "]]>".len();
        } else if rest.starts_with("</") {
            return Some(segments);
        } else if rest.starts_with('<') {
            return None;
        } else {
            let run_len = rest.find('<').unwrap_or(rest.len());
            let run = &rest[..run_len];
            if run.contains('&') {
                return None;
            }
            segments.push((run.to_string(), cursor));
            cursor += run_len;
        }
    }
}

/// Offset just past the `>` of an opening tag, respecting
/// quoted attribute values.
fn open_tag_end(elem: &str) -> Option<usize> {
    let mut quote: Option<char> = None;
    for (at, c) in elem.char_indices() {
        match quote {
            Some(q) => {
                if c == q {
                    quote = None;
                }
            }
            None if c == '"' || c == '\'' => quote = Some(c),
            None if c == '>' => return Some(at + 1),
            _ => {}
        }
    }
    None
}

/// Map a synthesized-content offset back to a `.mxml`
/// source offset through the segment list.
fn map_offset(segments: &[ScriptSegment], base: usize, offset: usize) -> Option<usize> {
    let rel = offset.checked_sub(base)?;
    let mut cursor = 0usize;
    for (text, src_base) in segments {
        if rel < cursor + text.len() {
            return Some(src_base + (rel - cursor));
        }
        cursor += text.len();
    }
    // One past the last segment (insertion at content end).
    segments
        .last()
        .map(|(text, src_base)| src_base + text.len())
        .filter(|_| rel == cursor)
}

/// XML local name → safe class identifier (the wrapper
/// class name bound: no file name reaches this API).
fn sanitize_class_name(name: &str) -> String {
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

fn span_at(src: &str, offset: usize, len: usize) -> Span {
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
