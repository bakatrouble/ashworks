//! E4X tag/content scanners shared by probing and element bodies.
//!
//! `mark` tracks the byte offset of the first character of the last token
//! the reference would scan in `start_state` (`Scanner.java:431`), because
//! `error(int)` anchors at `positionOfMark()` (`Parser.java:287-290`) and
//! `xmltext_state` never marks (`Scanner.java:1276-1312`).
//!
//! The scanners build the shared XML tree (`ash_ast::xml`) directly:
//! `{…}` embedded sources become holes through the caller's callback
//! (the lexer passes the source through as [`XmlCode`]; the parser
//! maps each hole source to an expression). Entity/`\uXXXX` decoding
//! of text and attribute values happens here, mirroring the runtime
//! `XML()` value.

use crate::decode::decode_with;
use crate::scan::{XmlCode, XmlOpen, XmlScanError, XmlScanOptions, line_col_at, range_at};
use ash_ast::xml::{XmlAttr, XmlAttrValue, XmlName, XmlNode, XmlQName};

/// Build one hole from an embedded `{…}` source (the callback maps
/// the recorded source/position to the caller's hole payload).
pub(crate) fn make_hole<H>(
    src: &str,
    code: String,
    at: usize,
    holes: &mut dyn FnMut(XmlCode) -> H,
) -> H {
    let (line, column) = line_col_at(src, at);
    holes(XmlCode {
        text: code,
        line,
        column,
        offset: at,
    })
}

/// One parsed open tag (`<name attrs>` / `<name attrs/>`).
pub(crate) struct OpenTag<H> {
    pub(crate) name: XmlName<H>,
    pub(crate) attrs: Vec<XmlAttr<H>>,
    pub(crate) self_closed: bool,
    /// Offset just past `>` / `/>`.
    pub(crate) end: usize,
}

/// `<name attrs>` or `<name attrs/>` at `pos` (which holds `<`).
///
/// `NotXml`: no tag name at all — the caller falls back to `<` as an
/// operator. `Bad`: a tag started but is malformed — a real error.
pub(crate) fn scan_xml_open<H>(
    src: &str,
    mut pos: usize,
    mark: &mut usize,
    holes: &mut dyn FnMut(XmlCode) -> H,
    options: XmlScanOptions,
) -> Result<OpenTag<H>, XmlOpen> {
    let bad = XmlOpen::Bad;
    pos += 1; // `<`
    skip_xml_ws(src, &mut pos);
    let mut attrs: Vec<XmlAttr<H>> = Vec::new();
    let name: XmlName<H>;
    if options.embedded_holes && src.get(pos..pos + 1) == Some("{") {
        let (code, end) = scan_embedded(src, pos, mark).map_err(bad)?;
        name = XmlName::Computed(make_hole(src, code, pos + 1, holes));
        pos = end;
    } else {
        let name_at = pos;
        let raw = scan_xml_name(src, &mut pos).map_err(|_| XmlOpen::NotXml)?;
        *mark = name_at;
        name = XmlName::Named(XmlQName::from_written(&raw));
    }
    loop {
        skip_xml_ws(src, &mut pos);
        if src.get(pos..pos + 2) == Some("/>") {
            *mark = pos;
            return Ok(OpenTag {
                name,
                attrs,
                self_closed: true,
                end: pos + 2,
            });
        }
        if src.get(pos..pos + 1) == Some(">") {
            *mark = pos;
            return Ok(OpenTag {
                name,
                attrs,
                self_closed: false,
                end: pos + 1,
            });
        }
        if pos >= src.len() {
            return Err(XmlOpen::Bad(XmlScanError::UnterminatedLiteral { at: pos }));
        }
        if options.embedded_holes && src.get(pos..pos + 1) == Some("{") {
            // Bare `{…}` in tag position (mirrors `XMLTagContent`'s
            // `{ Expression }` alternative).
            let at = pos;
            let (code, end) = scan_embedded(src, pos, mark).map_err(bad)?;
            attrs.push(XmlAttr {
                name: XmlName::Computed(make_hole(src, code, at + 1, holes)),
                value: None,
                span: range_at(src, at, end),
            });
            pos = end;
            continue;
        }
        let attr_at = pos;
        let raw = scan_xml_name(src, &mut pos)
            .map_err(|_| XmlOpen::Bad(XmlScanError::ExpectedAttributeName { at: attr_at }))?;
        *mark = attr_at;
        let attr_name = XmlName::Named(XmlQName::from_written(&raw));
        skip_xml_ws(src, &mut pos);
        let mut value = None;
        let mut attr_end = pos;
        if src.get(pos..pos + 1) == Some("=") {
            *mark = pos;
            pos += 1;
            skip_xml_ws(src, &mut pos);
            if let Some(q) = src.get(pos..pos + 1).filter(|s| *s == "'" || *s == "\"") {
                let quote = q.chars().next().unwrap_or('"');
                let (inner, end) = scan_quoted(src, pos, q).map_err(bad)?;
                *mark = pos;
                value = Some(XmlAttrValue::Quoted {
                    decoded: decode_with(&inner, options),
                    quote,
                });
                attr_end = end;
                pos = end;
            } else if options.embedded_holes && src.get(pos..pos + 1) == Some("{") {
                // `name={expr}` (mirrors `parseXMLAttribute` wrapping the
                // value in `[[ToXMLAttrString]]`, added by a later pass).
                let (code, end) = scan_embedded(src, pos, mark).map_err(bad)?;
                value = Some(XmlAttrValue::Hole(make_hole(src, code, pos + 1, holes)));
                attr_end = end;
                pos = end;
            } else {
                return Err(XmlOpen::Bad(XmlScanError::ExpectedAttributeValue {
                    at: pos,
                }));
            }
        }
        attrs.push(XmlAttr {
            name: attr_name,
            value,
            span: range_at(src, attr_at, attr_end),
        });
    }
}

pub(crate) fn skip_xml_ws(src: &str, pos: &mut usize) {
    while let Some(c) = src.get(*pos..*pos + 1) {
        if matches!(c, " " | "\t" | "\r" | "\n") {
            *pos += 1;
        } else {
            break;
        }
    }
}

fn is_xml_name_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | ':' | '.' | '-')
}

/// `[A-Za-z_:][A-Za-z0-9:._-]*` (mirrors the `XMLNAME` rules sketched in
/// `parseXMLName`; the scanner does not attempt the full XML name spec).
pub(crate) fn scan_xml_name(src: &str, pos: &mut usize) -> Result<String, XmlScanError> {
    let at = *pos;
    let mut name = String::new();
    while let Some(ch) = src.get(*pos..).and_then(|rest| rest.chars().next()) {
        if is_xml_name_char(ch) && (!name.is_empty() || ch != '.') {
            name.push(ch);
            *pos += ch.len_utf8();
        } else {
            break;
        }
    }
    if name.is_empty() {
        return Err(XmlScanError::InvalidName { at });
    }
    Ok(name)
}

/// `{…}` with nesting plus string/comment awareness (not regex-aware —
/// documented limitation). Returns the inner source and the offset
/// just past the closing `}`. `mark` is advanced to that `}`, mirroring
/// the last `start_state` token before `xmltext_state` resumes
/// (`Scanner.java:1276-1312`).
pub(crate) fn scan_embedded(
    src: &str,
    start: usize,
    mark: &mut usize,
) -> Result<(String, usize), XmlScanError> {
    let mut pos = start + 1; // `{`
    let mut depth = 1usize;
    let mut quote: Option<char> = None;
    while let Some(ch) = src.get(pos..).and_then(|rest| rest.chars().next()) {
        if let Some(q) = quote {
            if ch == '\\' {
                pos += 1;
                if let Some(next) = src.get(pos..).and_then(|rest| rest.chars().next()) {
                    pos += next.len_utf8();
                }
                continue;
            }
            if ch == q {
                quote = None;
            }
            pos += ch.len_utf8();
            continue;
        }
        if ch == '"' || ch == '\'' {
            quote = Some(ch);
            pos += 1;
            continue;
        }
        if ch == '/' && src.get(pos..pos + 2) == Some("//") {
            while let Some(c) = src.get(pos..).and_then(|rest| rest.chars().next()) {
                if c == '\n' {
                    break;
                }
                pos += c.len_utf8();
            }
            continue;
        }
        if ch == '/' && src.get(pos..pos + 2) == Some("/*") {
            let end = find_from(src, pos + 2, "*/")
                .ok_or(XmlScanError::UnterminatedEmbedded { at: start })?
                + 2;
            pos = end;
            continue;
        }
        if ch == '{' {
            depth += 1;
            if depth > 512 {
                return Err(XmlScanError::EmbeddedNestingTooDeep { at: pos });
            }
        } else if ch == '}' {
            depth -= 1;
            if depth == 0 {
                *mark = pos;
                return Ok((src[start + 1..pos].to_string(), pos + 1));
            }
        }
        pos += ch.len_utf8();
    }
    Err(XmlScanError::UnterminatedEmbedded { at: start })
}

/// Quoted attribute value: returns the inner text (quotes stripped)
/// and the offset just past the closing quote. No escape processing
/// (XML attributes use entities, decoded by the caller).
fn scan_quoted(src: &str, start: usize, quote: &str) -> Result<(String, usize), XmlScanError> {
    let mut pos = start + 1;
    while let Some(ch) = src.get(pos..).and_then(|rest| rest.chars().next()) {
        pos += ch.len_utf8();
        if src.get(pos - ch.len_utf8()..pos) == Some(quote) {
            return Ok((src[start + 1..pos - 1].to_string(), pos));
        }
    }
    Err(XmlScanError::UnterminatedQuoted { at: start })
}

/// A `<!--…-->` / `<![CDATA[…]]>` / `<?…?>` node at `pos`, if one
/// starts there. Any other `<!…>` is the plain syntax error (probed:
/// not valid E4X content).
pub(crate) fn scan_markup_node<H>(
    src: &str,
    pos: usize,
    options: XmlScanOptions,
) -> Result<Option<(XmlNode<H>, usize)>, XmlScanError> {
    for (open, close) in [("<!--", "-->"), ("<![CDATA[", "]]>"), ("<?", "?>")] {
        if src.get(pos..pos + open.len()) == Some(open) {
            let inner_start = pos + open.len();
            let Some(close_at) = find_from(src, inner_start, close) else {
                return Err(XmlScanError::Syntax { at: pos });
            };
            let end = close_at + close.len();
            let inner = src[inner_start..close_at].to_string();
            let span = range_at(src, pos, end);
            let node = match open {
                "<!--" => XmlNode::Comment { text: inner, span },
                "<![CDATA[" => XmlNode::CData { text: inner, span },
                _ => XmlNode::Pi { text: inner, span },
            };
            return Ok(Some((node, end)));
        }
    }
    if src.get(pos..pos + 2) == Some("<!") {
        if options.declarations {
            let (inner, end) = scan_decl(src, pos)?;
            let span = range_at(src, pos, end);
            return Ok(Some((XmlNode::Decl { text: inner, span }, end)));
        }
        return Err(XmlScanError::Syntax { at: pos });
    }
    Ok(None)
}

/// A `<!…>` declaration (e.g. `<!DOCTYPE …>` without the brackets):
/// inner text verbatim. The scan respects quoted strings and an
/// internal subset `[ … ]`, whose nested `>` do not close it.
fn scan_decl(src: &str, pos: usize) -> Result<(String, usize), XmlScanError> {
    let mut at = pos + 2;
    let mut depth = 0u32;
    let mut quote: Option<char> = None;
    while let Some(ch) = src.get(at..).and_then(|rest| rest.chars().next()) {
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            }
        } else {
            match ch {
                '"' | '\'' => quote = Some(ch),
                '[' => depth += 1,
                ']' => depth = depth.saturating_sub(1),
                '>' if depth == 0 => {
                    return Ok((src[pos + 2..at].to_string(), at + 1));
                }
                _ => {}
            }
        }
        at += ch.len_utf8();
    }
    Err(XmlScanError::Syntax { at: pos })
}

/// A top-level `<!--…-->`, `<![CDATA[…]]>`, or `<?…?>` literal node
/// (each is a complete XML value). `Ok(None)` = not one of these.
pub(crate) fn scan_xml_markup_decl<H>(
    src: &str,
    start: usize,
    options: XmlScanOptions,
) -> Result<Option<(XmlNode<H>, usize)>, XmlScanError> {
    scan_markup_node(src, start, options)
}

fn find_from(src: &str, from: usize, needle: &str) -> Option<usize> {
    src.get(from..)?.find(needle).map(|off| from + off)
}
