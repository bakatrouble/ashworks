//! E4X tag/content scanners shared by probing and element bodies.
//!
//! `mark` tracks the byte offset of the first character of the last token
//! the reference would scan in `start_state` (`Scanner.java:431`), because
//! `error(int)` anchors at `positionOfMark()` (`Parser.java:287-290`) and
//! `xmltext_state` never marks (`Scanner.java:1276-1312`).

use super::token::sat_u32;
use super::xml::{XmlOpen, XmlSeg};

/// `<name attrs>` or `<name attrs/>` at `pos` (which holds `<`); shared
/// buffers collect markup text and `{…}` sources. Returns the offset past
/// `>` / `/>`, the open tag name (`None` for a computed `<{…}>` open tag),
/// and whether it self-closed. Content scanning is the caller's job.
///
/// `NotXml`: no tag name at all — the caller falls back to `<` as an
/// operator. `Bad`: a tag started but is malformed — a real error.
pub(crate) fn scan_xml_open(
    src: &str,
    mut pos: usize,
    out: &mut Vec<XmlSeg>,
    text: &mut String,
    mark: &mut usize,
) -> Result<(usize, Option<String>, bool), XmlOpen> {
    let bad = XmlOpen::Bad;
    pos += 1; // `<`
    skip_xml_ws(src, &mut pos);
    let mut open_name: Option<String> = None;
    if src.get(pos..pos + 1) == Some("{") {
        let (code, end) = scan_embedded(src, pos, mark).map_err(bad)?;
        push_code(src, out, text, code, pos + 1);
        pos = end;
    } else {
        let name_at = pos;
        let name = scan_xml_name(src, &mut pos).map_err(|_| XmlOpen::NotXml)?;
        *mark = name_at;
        text.push('<');
        text.push_str(&name);
        open_name = Some(name);
    }
    loop {
        skip_xml_ws(src, &mut pos);
        if src.get(pos..pos + 2) == Some("/>") {
            *mark = pos;
            text.push_str("/>");
            return Ok((pos + 2, open_name, true));
        }
        if src.get(pos..pos + 1) == Some(">") {
            *mark = pos;
            text.push('>');
            return Ok((pos + 1, open_name, false));
        }
        if pos >= src.len() {
            return Err(XmlOpen::Bad("unterminated XML literal".to_string()));
        }
        if src.get(pos..pos + 1) == Some("{") {
            // Bare `{…}` in tag position (mirrors `XMLTagContent`'s
            // `{ Expression }` alternative).
            let (code, end) = scan_embedded(src, pos, mark).map_err(bad)?;
            push_code(src, out, text, code, pos + 1);
            pos = end;
            continue;
        }
        let attr_at = pos;
        let attr = scan_xml_name(src, &mut pos)
            .map_err(|_| XmlOpen::Bad("expected attribute name or `>` in XML tag".to_string()))?;
        *mark = attr_at;
        text.push(' ');
        text.push_str(&attr);
        skip_xml_ws(src, &mut pos);
        if src.get(pos..pos + 1) == Some("=") {
            *mark = pos;
            text.push('=');
            pos += 1;
            skip_xml_ws(src, &mut pos);
            if let Some(q) = src.get(pos..pos + 1).filter(|s| *s == "'" || *s == "\"") {
                let (lit, end) = scan_quoted(src, pos, q).map_err(bad)?;
                *mark = pos;
                text.push_str(&lit);
                pos = end;
            } else if src.get(pos..pos + 1) == Some("{") {
                // `name={expr}` (mirrors `parseXMLAttribute` wrapping the
                // value in `[[ToXMLAttrString]]`, added by a later pass).
                let (code, end) = scan_embedded(src, pos, mark).map_err(bad)?;
                text.push('"');
                push_code(src, out, text, code, pos + 1);
                text.push('"');
                pos = end;
            } else {
                return Err(XmlOpen::Bad(
                    "expected string or `{expression}` for XML attribute value".to_string(),
                ));
            }
        }
    }
}

/// Record a `{…}` source with its absolute position so the parser can
/// report snippet diagnostics where the reference does.
fn push_code(src: &str, out: &mut Vec<XmlSeg>, text: &mut String, code: String, at: usize) {
    flush_xml_text(out, text);
    let (line, column) = line_col_at(src, at);
    out.push(XmlSeg::Code {
        text: code,
        line,
        column,
        offset: at,
    });
}

/// 1-based line and column of `offset` in `src` (clamped to its end).
pub(crate) fn line_col_at(src: &str, offset: usize) -> (u32, u32) {
    let prefix = &src[..offset.min(src.len())];
    let line = sat_u32(prefix.bytes().filter(|&b| b == b'\n').count()) + 1;
    let column = prefix
        .rfind('\n')
        .map_or(sat_u32(prefix.chars().count()) + 1, |nl| {
            sat_u32(prefix[nl + 1..].chars().count()) + 1
        });
    (line, column)
}

/// How the content scan finished (`Parser.java:1232-1260`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ContentEnd {
    pub(crate) pos: usize,
    /// `true` when a `</…>` closed the element, `false` when EOS was
    /// reached inside it (`kError_Lexical_NoMatchingTag`).
    pub(crate) closed: bool,
}

/// Maximum nested-element depth in one XML literal (the content scanner
/// recurses per element; 256 is far beyond real markup).
const MAX_XML_DEPTH: u32 = 256;

/// Element content up to its `</…>` (mirrors `parseXMLElementContent`,
/// `Parser.java:1446-1493`); comments, CDATA, and processing instructions
/// are kept as raw text. The close tag name is *not* compared with the open
/// name: `parseXMLElement` (`Parser.java:1245-1259`) only matches token
/// shapes and accepts whatever `XMLNAME` follows `</`. Reaching EOS inside
/// the element is a normal return with `closed: false`, which the caller
/// turns into `kError_Lexical_NoMatchingTag` at `positionOfMark`
/// (`Parser.java:1240-1244`).
pub(crate) fn scan_xml_content(
    src: &str,
    mut pos: usize,
    out: &mut Vec<XmlSeg>,
    text: &mut String,
    mark: &mut usize,
    depth: u32,
) -> Result<ContentEnd, String> {
    if depth > MAX_XML_DEPTH {
        return Err("XML literal nesting too deep".to_string());
    }
    loop {
        if src.get(pos..pos + 2) == Some("</") {
            *mark = pos;
            pos += 2;
            skip_xml_ws(src, &mut pos);
            if src.get(pos..pos + 1) == Some(">") {
                // `</>` — tolerated empty close (mirrors Java's
                // `kError_MissingXMLTagName`-then-continue path).
                return Ok(ContentEnd {
                    pos: pos + 1,
                    closed: true,
                });
            }
            if src.get(pos..pos + 1) == Some("{") {
                let (code, end) = scan_embedded(src, pos, mark)?;
                push_code(src, out, text, code, pos + 1);
                pos = end;
            } else {
                let name_at = pos;
                let name = scan_xml_name(src, &mut pos)
                    .map_err(|_| "expected tag name in XML close tag".to_string())?;
                *mark = name_at;
                text.push_str("</");
                text.push_str(&name);
            }
            skip_xml_ws(src, &mut pos);
            if src.get(pos..pos + 1) != Some(">") {
                return Err("expected `>` to close XML tag".to_string());
            }
            // The close tag's `>` is markup text too (`</b>`).
            *mark = pos;
            text.push('>');
            return Ok(ContentEnd {
                pos: pos + 1,
                closed: true,
            });
        }
        if src.get(pos..pos + 4) == Some("<!--") {
            let end =
                find_from(src, pos + 4, "-->").ok_or_else(|| "Syntax error.".to_string())? + 3;
            flush_xml_text(out, text);
            out.push(XmlSeg::Raw(src[pos..end].to_string()));
            pos = end;
            continue;
        }
        if src.get(pos..pos + 9) == Some("<![CDATA[") {
            // Unterminated markup sections are the plain lexical error
            // (`kError_Lexical_SyntaxError`), probed against mxmlc.
            let end =
                find_from(src, pos + 9, "]]>").ok_or_else(|| "Syntax error.".to_string())? + 3;
            flush_xml_text(out, text);
            out.push(XmlSeg::Raw(src[pos..end].to_string()));
            pos = end;
            continue;
        }
        if src.get(pos..pos + 2) == Some("<?") {
            let end = find_from(src, pos + 2, "?>").ok_or_else(|| "Syntax error.".to_string())? + 2;
            flush_xml_text(out, text);
            out.push(XmlSeg::Raw(src[pos..end].to_string()));
            pos = end;
            continue;
        }
        if src.get(pos..pos + 2) == Some("<!") {
            // Any other `<!…>` markup (DOCTYPE &c.) is not valid E4X
            // content: the reference scanner reports the plain syntax
            // error (probed).
            return Err("Syntax error.".to_string());
        }
        if src.get(pos..pos + 1) == Some("<") {
            // A nested `<` always opens an element here (bare `<` must be
            // `&lt;` in XML); an open-tag failure is malformed, not a
            // fallback.
            let (after_open, _name, self_closed) = scan_xml_open(src, pos, out, text, mark)
                .map_err(|e| match e {
                    XmlOpen::NotXml => "invalid xml name".to_string(),
                    XmlOpen::Bad(msg) => msg,
                })?;
            pos = if self_closed {
                after_open
            } else {
                scan_xml_content(src, after_open, out, text, mark, depth + 1)?.pos
            };
            continue;
        }
        if src.get(pos..pos + 1) == Some("{") {
            let (code, end) = scan_embedded(src, pos, mark)?;
            push_code(src, out, text, code, pos + 1);
            pos = end;
            continue;
        }
        if pos >= src.len() {
            // Not an error here: `parseXMLElement` reports
            // `kError_Lexical_NoMatchingTag` at `positionOfMark`.
            return Ok(ContentEnd { pos, closed: false });
        }
        let Some(ch) = src.get(pos..).and_then(|s| s.chars().next()) else {
            return Ok(ContentEnd { pos, closed: false });
        };
        text.push(ch);
        pos += ch.len_utf8();
    }
}

fn flush_xml_text(out: &mut Vec<XmlSeg>, text: &mut String) {
    if !text.is_empty() {
        out.push(XmlSeg::Text(std::mem::take(text)));
    }
}

fn skip_xml_ws(src: &str, pos: &mut usize) {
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
/// `parseXMLName`; the spike does not attempt the full XML name spec).
fn scan_xml_name(src: &str, pos: &mut usize) -> Result<String, String> {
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
        return Err("invalid xml name".to_string());
    }
    Ok(name)
}

/// `{…}` with nesting plus string/comment awareness (not regex-aware —
/// documented spike limitation). Returns the inner source and the offset
/// just past the closing `}`. `mark` is advanced to that `}`, mirroring
/// the last `start_state` token before `xmltext_state` resumes
/// (`Scanner.java:1276-1312`).
fn scan_embedded(src: &str, start: usize, mark: &mut usize) -> Result<(String, usize), String> {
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
                .ok_or_else(|| "unterminated `{…}` in XML literal".to_string())?
                + 2;
            pos = end;
            continue;
        }
        if ch == '{' {
            depth += 1;
            if depth > 512 {
                return Err("embedded expression nesting too deep".to_string());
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
    Err("unterminated `{…}` in XML literal".to_string())
}

/// `"…"` / `'…'` including quotes, no escape processing (XML attributes use
/// entities, kept raw for a later pass).
fn scan_quoted(src: &str, start: usize, quote: &str) -> Result<(String, usize), String> {
    let mut pos = start + 1;
    while let Some(ch) = src.get(pos..).and_then(|rest| rest.chars().next()) {
        pos += ch.len_utf8();
        if src.get(pos - ch.len_utf8()..pos) == Some(quote) {
            return Ok((src[start..pos].to_string(), pos));
        }
    }
    Err("unterminated string in XML tag".to_string())
}

/// A top-level `<!--…-->`, `<![CDATA[…]]>`, `<?…?>`, or `<!…>` literal
/// (each is a complete XML value). `Ok(None)` = not one of these.
pub(crate) fn scan_xml_markup_decl(
    src: &str,
    start: usize,
) -> Result<Option<(XmlSeg, usize)>, String> {
    for (open, close) in [("<!--", "-->"), ("<![CDATA[", "]]>"), ("<?", "?>")] {
        if src.get(start..start + open.len()) == Some(open) {
            let Some(close_at) = find_from(src, start + open.len(), close) else {
                // Unterminated markup sections are the plain lexical
                // error (Java `kError_Lexical_SyntaxError`); the cursor
                // swallows an unterminated comment to end of input like
                // Java `skiperror(XML)`.
                return Err("Syntax error.".to_string());
            };
            let end = close_at + close.len();
            return Ok(Some((XmlSeg::Raw(src[start..end].to_string()), end)));
        }
    }
    if src.get(start..start + 2) == Some("<!") {
        // `<!--` / `<![CDATA[` are handled above; any other `<!…>`
        // markup is a plain syntax error in an XML literal (probed).
        return Err("Syntax error.".to_string());
    }
    Ok(None)
}

fn find_from(src: &str, from: usize, needle: &str) -> Option<usize> {
    src.get(from..)?.find(needle).map(|off| from + off)
}
