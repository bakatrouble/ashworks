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
//! `ASLinter`. The port mirrors that per block (class name
//! = root short name; no file name in API — ctor-name
//! bound only), remapping findings to exact `.mxml`
//! offsets; in-script directives are honored. Forms with
//! exact maps lint: plain text, CDATA, entity-escaped
//! text (FU10 per-byte decoded→source map; a diagnostic
//! on a decoded char lands on its entity's source start,
//! one past it past the entity). Element/comment/PI
//! children skip the block (pinned); AS-parse-failing
//! blocks are skipped (Royale additionally reports
//! synthesized tokenization problems — divergence).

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
        let content: String = segments.iter().map(|seg| seg.text.as_str()).collect();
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

/// One content segment: decoded text plus, for every
/// decoded byte offset (`0..=text.len()`), the source
/// offset it maps to. Plain/CDATA chars map 1:1; a
/// decoded entity char maps its start offset to the
/// entity's source start (pinned convention) and the
/// offset one past it to just past the entity — interior
/// bytes of multi-byte chars map to the char/entity
/// start (lexer offsets are char boundaries, so interior
/// entries are defined only to keep the map total and
/// monotone).
struct ScriptSegment {
    text: String,
    src_offsets: Vec<usize>,
}

/// Extract a Script element's content segments by
/// scanning the source slice (roxmltree merges adjacent
/// text/CDATA children into one node whose range covers
/// only the first slice, so child ranges cannot be
/// trusted for offsets). Text runs are XML-decoded with
/// the offset map above. Returns `None` (block skipped)
/// for any markup other than CDATA sections and the
/// closing tag, or an entity the decoder cannot resolve
/// exactly (invalid references are already refused by
/// the roxmltree parse gate; this is belt-and-braces).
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
            let base = cursor + "<![CDATA[".len();
            segments.push(ScriptSegment {
                text: stripped[..end].to_string(),
                src_offsets: (base..=base + end).collect(),
            });
            cursor += "<![CDATA[".len() + end + "]]>".len();
        } else if rest.starts_with("</") {
            return Some(segments);
        } else if rest.starts_with('<') {
            return None;
        } else {
            let run_len = rest.find('<').unwrap_or(rest.len());
            segments.push(decode_text_run(&rest[..run_len], cursor)?);
            cursor += run_len;
        }
    }
}

/// Decode one plain-text run (entity references resolved,
/// everything else verbatim) with its offset map.
/// `base` is the run's source offset.
fn decode_text_run(run: &str, base: usize) -> Option<ScriptSegment> {
    let bytes = run.as_bytes();
    let mut text = String::new();
    let mut src_offsets = Vec::with_capacity(run.len() + 1);
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'&' {
            let semi = run[i..].find(';')?;
            let decoded = resolve_entity(&run[i + 1..i + semi])?;
            let mut buf = [0u8; 4];
            let enc = decoded.encode_utf8(&mut buf);
            for _ in 0..enc.len() {
                src_offsets.push(base + i);
            }
            text.push_str(enc);
            i += semi + 1;
        } else {
            let ch = run[i..].chars().next()?;
            for _ in 0..ch.len_utf8() {
                src_offsets.push(base + i);
            }
            text.push(ch);
            i += ch.len_utf8();
        }
    }
    src_offsets.push(base + run.len());
    Some(ScriptSegment { text, src_offsets })
}

/// Resolve one XML entity body (between `&` and `;`):
/// the five predefined names, or a decimal/hex numeric
/// character reference to a valid XML char.
fn resolve_entity(name: &str) -> Option<char> {
    match name {
        "lt" => Some('<'),
        "gt" => Some('>'),
        "amp" => Some('&'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        _ => {
            let codepoint = match name.strip_prefix("#x") {
                Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                None => name.strip_prefix('#')?.parse::<u32>().ok()?,
            };
            if !is_valid_xml_char(codepoint) {
                return None;
            }
            char::from_u32(codepoint)
        }
    }
}

fn is_valid_xml_char(cp: u32) -> bool {
    matches!(cp, 0x9 | 0xA | 0xD | 0x20..=0xD7FF | 0xE000..=0xFFFD | 0x10000..=0x0010_FFFF)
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
/// source offset through the segment offset maps.
fn map_offset(segments: &[ScriptSegment], base: usize, offset: usize) -> Option<usize> {
    let rel = offset.checked_sub(base)?;
    let mut cursor = 0usize;
    for seg in segments {
        if rel < cursor + seg.text.len() {
            return seg.src_offsets.get(rel - cursor).copied();
        }
        cursor += seg.text.len();
    }
    // One past the last segment (insertion at content end).
    if rel == cursor {
        return segments
            .last()
            .and_then(|seg| seg.src_offsets.last().copied());
    }
    None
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
