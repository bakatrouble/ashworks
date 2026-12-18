//! `<fx:Script>` AS delegation for `lint_mxml` (split
//! out for the line cap): per-block synthesized class
//! wrappers, source-scan content extraction with exact
//! offset maps, and finding remapping. See the module
//! docs in `lint_mxml` for semantics.

use crate::asformat::lint::{Diagnostic, LintOptions, lint_source};
use crate::asformat::lint_mxml::{sanitize_class_name, span_at};
use roxmltree::Document;

/// Royale MXML namespace URIs whose `Script` tags delegate
/// to the AS linter (`IMXMLLanguageConstants`).
const SCRIPT_NAMESPACES: [&str; 3] = [
    "http://www.adobe.com/2006/mxml",
    "http://ns.adobe.com/mxml/2009",
    "http://ns.adobe.com/mxml/2012",
];

/// Lint every `<fx:Script>`-family block's contents as AS
/// (see module docs). Unmappable blocks are skipped;
/// AS-parse-failing blocks emit one mapped parse-error.
pub(crate) fn lint_scripts(
    doc: &Document<'_>,
    src: &str,
    opts: &LintOptions,
    out: &mut Vec<Diagnostic>,
    file_name: Option<&str>,
) {
    let root_short = doc.root_element().tag_name().name();
    let (class_name, extends) = match file_name {
        // Royale verbatim: stem before the first `.`, no
        // sanitization; `extends` the root short name.
        Some(name) => (
            name.split('.').next().unwrap_or(name).to_string(),
            format!(" extends {root_short}"),
        ),
        None => (sanitize_class_name(root_short), String::new()),
    };
    let mut wrapper_failure_reported = false;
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
        let header = format!(
            "/* @linter:off */package{{public class {class_name}{extends}{{/* @linter:on */\n"
        );
        let synth = format!("{header}{content}/* @linter:off */}}}}");
        let base = header.len();
        let diags = match lint_source(&synth, opts) {
            Ok(diags) => diags,
            Err(failure) => {
                // Royale reports synthesized-file problems and
                // continues (FU12). Content-offset failures emit
                // one mapped parse-error per block. Header/footer
                // failures (e.g. an invalid wrapper class name)
                // emit once per file at the first affected
                // block's open-tag end (FU14; Royale synthesizes
                // one file, so its multiplicity is per file).
                if (base..=base + content.len()).contains(&failure.offset)
                    && let Some(src_off) = map_offset(&segments, base, failure.offset)
                {
                    let span = span_at(src, src_off, 0);
                    out.push(Diagnostic {
                        rule: None,
                        offset: src_off,
                        line: span.line,
                        column: span.column,
                        message: failure.message,
                    });
                } else if !wrapper_failure_reported
                    && let Some(end) = open_tag_end(&src[node.range()])
                {
                    let src_off = node.range().start + end;
                    let span = span_at(src, src_off, 0);
                    out.push(Diagnostic {
                        rule: None,
                        offset: src_off,
                        line: span.line,
                        column: span.column,
                        message: failure.message,
                    });
                    wrapper_failure_reported = true;
                }
                continue;
            }
        };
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
/// the offset map above; comment/PI/element children are
/// pure gaps (Royale concatenates direct text children
/// with no separator). Returns `None` (block skipped)
/// only for an entity the decoder cannot resolve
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
        } else if rest.starts_with("<!--") {
            // XML comment child: Royale contributes empty
            // compilable text (a pure gap, no separator).
            cursor += rest.find("-->")? + 3;
        } else if rest.starts_with("<?") {
            // Processing instruction: likewise excluded.
            cursor += rest.find("?>")? + 2;
        } else if rest.starts_with('<') {
            // Element child: Royale includes only direct
            // text children, so the whole subtree is a gap.
            cursor += skip_element(rest)?;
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

/// Consume one element subtree starting at `<` (its
/// open tag through the matching close tag), respecting
/// quoted attribute values, comments, PIs, and CDATA
/// sections inside it. Returns bytes consumed.
fn skip_element(rest: &str) -> Option<usize> {
    let first_end = open_tag_end(rest)?;
    if rest[..first_end].trim_end().ends_with("/>") {
        return Some(first_end);
    }
    let mut depth = 1usize;
    let mut pos = first_end;
    loop {
        let tail = &rest[pos..];
        pos += tail.find('<')?;
        let t = &rest[pos..];
        if t.starts_with("<!--") {
            pos += t.find("-->")? + 3;
        } else if let Some(stripped) = t.strip_prefix("<![CDATA[") {
            pos += "<![CDATA[".len() + stripped.find("]]>")? + "]]>".len();
        } else if t.starts_with("<?") {
            pos += t.find("?>")? + 2;
        } else if t.starts_with("</") {
            pos += t.find('>')? + 1;
            depth -= 1;
            if depth == 0 {
                return Some(pos);
            }
        } else {
            let end = open_tag_end(t)?;
            if !t[..end].trim_end().ends_with("/>") {
                depth += 1;
            }
            pos += end;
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
