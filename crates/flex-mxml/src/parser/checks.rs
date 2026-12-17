//! Document-structure checks the reference scanner/builder run inline
//! (`MxmlScanner` prolog + namespace handling, `InterfaceCompiler`
//! inline-class registration): pure text helpers shared by `scan` and
//! the productions.

use super::ParseError;
use crate::dom::Node;

const MXML_2009: &str = "http://ns.adobe.com/mxml/2009";
const MXML_2006: &str = "http://www.adobe.com/2006/mxml";
const FXG_2008: &str = "http://ns.adobe.com/fxg/2008";

/// AS3 reserved words (`StandardDefs.as3ReservedWords`): never valid
/// class names.
const RESERVED_WORDS: &[&str] = &[
    "as",
    "break",
    "case",
    "catch",
    "class",
    "continue",
    "default",
    "do",
    "else",
    "extends",
    "false",
    "final",
    "finally",
    "for",
    "function",
    "goto",
    "if",
    "implements",
    "import",
    "in",
    "include",
    "instanceof",
    "interface",
    "is",
    "namespace",
    "new",
    "null",
    "package",
    "private",
    "protected",
    "public",
    "return",
    "static",
    "super",
    "switch",
    "synchronized",
    "this",
    "throw",
    "transient",
    "true",
    "try",
    "typeof",
    "use",
    "var",
    "void",
    "volatile",
    "while",
    "with",
];

/// `TextParser.isValidIdentifier`: Java identifier shape (letter, `_` or
/// `$` first; letters/digits/`_`/`$` after) and not a reserved word.
pub(crate) fn is_valid_as_identifier(id: &str) -> bool {
    let mut chars = id.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !(first.is_alphabetic() || first == '_' || first == '$') {
        return false;
    }
    if !chars.all(|c| c.is_alphanumeric() || c == '_' || c == '$') {
        return false;
    }
    !RESERVED_WORDS.contains(&id)
}

/// `1`-based (line, column) of the `<` opening the tag that ends at byte
/// offset `end` (attribute values cannot contain a raw `<`).
pub(crate) fn tag_position(source: &str, end: usize) -> (u32, u32) {
    let end = end.min(source.len());
    let start = source[..end].rfind('<').unwrap_or(0);
    let line = u32::try_from(source[..start].matches('\n').count())
        .unwrap_or(u32::MAX)
        .saturating_add(1);
    let line_start = source[..start].rfind('\n').map_or(0, |i| i + 1);
    let col = u32::try_from(source[line_start..start].chars().count())
        .unwrap_or(u32::MAX)
        .saturating_add(1);
    (line, col)
}

/// `1`-based (line, column) just past byte offset `end` — the SAX
/// locator position when a namespace declaration on the tag ending
/// there conflicts (`startPrefixMapping` fires after the start tag).
pub(crate) fn position_after(source: &str, end: usize) -> (u32, u32) {
    let end = end.min(source.len());
    let line = u32::try_from(source[..end].matches('\n').count())
        .unwrap_or(u32::MAX)
        .saturating_add(1);
    let line_start = source[..end].rfind('\n').map_or(0, |i| i + 1);
    let col = u32::try_from(source[line_start..end].chars().count())
        .unwrap_or(u32::MAX)
        .saturating_add(1);
    (line, col)
}

/// `MxmlScanner.startPrefixMapping` language-version guard: the first
/// language namespace (2009, 2006, or FXG 2008) wins for the document;
/// a second, different one is a scanner error at the locator position
/// just past the declaring tag.
pub(crate) fn language_conflict(
    language_namespace: &mut Option<String>,
    decls: &[(String, String)],
    source: &str,
    end: usize,
) -> Option<ParseError> {
    for (_, uri) in decls {
        if uri == MXML_2009 || uri == MXML_2006 || uri == FXG_2008 {
            match language_namespace {
                None => *language_namespace = Some(uri.clone()),
                Some(existing) if existing != uri => {
                    let (line, col) = position_after(source, end);
                    return Some(ParseError::ConflictingLanguageNamespace {
                        line,
                        col,
                        ns1: existing.clone(),
                        ns2: uri.clone(),
                    });
                }
                Some(_) => {}
            }
        }
    }
    None
}

/// Prolog `<?xml …?>` guard: an XML-declaration-shaped PI anywhere but
/// byte offset 0 is a reserved-target PI to the XML parser (leading
/// comments/PIs count as content), reported at the character just
/// after the `xml` target (`InterfaceCompiler` remaps the scanner
/// error to `WhitespaceBeforePI`).
pub(crate) fn leading_xml_pi_error(source: &str) -> Option<ParseError> {
    let bytes = source.as_bytes();
    let mut pos = 0usize;
    loop {
        while pos < bytes.len() && matches!(bytes[pos], b' ' | b'\t' | b'\n' | b'\r') {
            pos += 1;
        }
        if bytes[pos..].starts_with(b"<!--") {
            let rel = source[pos + 4..].find("-->")?;
            pos += 4 + rel + 3;
        } else if bytes[pos..].starts_with(b"<?") {
            let start = pos + 2;
            let mut end = start;
            while end < bytes.len()
                && !matches!(bytes[end], b' ' | b'\t' | b'\n' | b'\r' | b'?' | b'>')
            {
                end += 1;
            }
            let target = &source[start..end];
            if target.eq_ignore_ascii_case("xml") {
                if pos == 0 && target == "xml" {
                    return None;
                }
                let (line, col) = position_after(source, end);
                return Some(ParseError::WhitespaceBeforePi { line, col });
            }
            let rel = source[end..].find("?>")?;
            pos = end + rel + 2;
        } else if bytes[pos..].starts_with(b"<!DOCTYPE") {
            let rel = source[pos..].find('>')?;
            pos += rel + 1;
        } else {
            return None;
        }
    }
}

/// `(qualified name, line, col)` of an element child for the
/// inline-component second-root error; tag-less language nodes fall
/// back to the enclosing tag's position and their variant name.
pub(crate) fn child_element(node: &Node, fallback: (u32, u32)) -> (String, u32, u32) {
    match node {
        Node::Application { tag, .. }
        | Node::Component { tag, .. }
        | Node::Anonymous { tag, .. } => (tag.qualified(), tag.line, tag.col),
        Node::Script { .. } => ("Script".to_string(), fallback.0, fallback.1),
        Node::Style { .. } => ("Style".to_string(), fallback.0, fallback.1),
        Node::Metadata { .. } => ("Metadata".to_string(), fallback.0, fallback.1),
        Node::Declarations { .. } => ("Declarations".to_string(), fallback.0, fallback.1),
        Node::State { .. } => ("State".to_string(), fallback.0, fallback.1),
        Node::Array { .. } => ("Array".to_string(), fallback.0, fallback.1),
        Node::Primitive { .. } => ("String".to_string(), fallback.0, fallback.1),
        Node::Binding { .. } => ("Binding".to_string(), fallback.0, fallback.1),
        Node::HttpService { .. } => ("HTTPService".to_string(), fallback.0, fallback.1),
        Node::RemoteObject { .. } => ("RemoteObject".to_string(), fallback.0, fallback.1),
        Node::WebService { .. } => ("WebService".to_string(), fallback.0, fallback.1),
        Node::Operation { .. } => ("operation".to_string(), fallback.0, fallback.1),
        Node::Method { .. } => ("method".to_string(), fallback.0, fallback.1),
        Node::Arguments { .. } => ("arguments".to_string(), fallback.0, fallback.1),
        Node::Model { .. } => ("Model".to_string(), fallback.0, fallback.1),
        Node::Xml { .. } => ("XML".to_string(), fallback.0, fallback.1),
        Node::XmlList { line, .. } => ("XMLList".to_string(), *line, fallback.1),
        Node::Vector { .. } => ("Vector".to_string(), fallback.0, fallback.1),
        Node::Library { .. } => ("Library".to_string(), fallback.0, fallback.1),
        Node::Definition { .. } => ("Definition".to_string(), fallback.0, fallback.1),
        Node::Private { .. } => ("Private".to_string(), fallback.0, fallback.1),
        Node::DesignLayer { .. } => ("DesignLayer".to_string(), fallback.0, fallback.1),
        Node::Reparent { .. } => ("Reparent".to_string(), fallback.0, fallback.1),
        Node::InlineComponent { .. } => ("Component".to_string(), fallback.0, fallback.1),
        Node::Request { .. } => ("request".to_string(), fallback.0, fallback.1),
        Node::Text(text) => (text.clone(), fallback.0, fallback.1),
    }
}

/// One open-tag's namespace resolution: language-conflict check, scope
/// merge, and prefix lookup. `push` (non-empty elements) keeps the
/// merged scope for children; empty elements resolve against a merged
/// copy without pushing.
#[allow(
    clippy::too_many_arguments,
    reason = "scanner state (scopes, language namespace, source position) threads through both tag arms"
)]
pub(crate) fn resolve_open(
    scopes: &mut Vec<std::collections::HashMap<String, String>>,
    language_namespace: &mut Option<String>,
    source: &str,
    end: usize,
    prefix: &str,
    decls: &[(String, String)],
    push: bool,
) -> Result<String, ParseError> {
    if let Some(error) = language_conflict(language_namespace, decls, source, end) {
        return Err(error);
    }
    let mut scope = scopes.last().cloned().unwrap_or_default();
    if decls.is_empty() && !push {
        return Ok(scopes
            .iter()
            .rev()
            .find_map(|s| s.get(prefix))
            .cloned()
            .unwrap_or_default());
    }
    scope.extend(decls.iter().cloned());
    let namespace = scope.get(prefix).cloned().unwrap_or_default();
    if push {
        scopes.push(scope);
    }
    Ok(namespace)
}

/// Build the [`Tok::Open`] for one start/empty tag: position, namespace
/// resolution, and language classification in one place.
#[allow(
    clippy::too_many_arguments,
    reason = "scanner state (scopes, language namespace, source position, tag payload) threads through register_open"
)]
#[allow(
    clippy::too_many_lines,
    reason = "mirrors the MxmlScanner startElement sequence (position, namespaces, classification)"
)]
pub(crate) fn register_open(
    scopes: &mut Vec<std::collections::HashMap<String, String>>,
    language_namespace: &mut Option<String>,
    source: &str,
    end: usize,
    prefix: &str,
    local: &str,
    attrs: Vec<crate::dom::Attribute>,
    decls: &[(String, String)],
    push_scope: bool,
) -> Result<super::Tok, ParseError> {
    let (line, col) = tag_position(source, end);
    // `end` sits just past the closing `>`: its line is the tag's
    // end-of-start-tag line.
    let end_line = position_after(source, end.saturating_sub(1)).0;
    let namespace = resolve_open(
        scopes,
        language_namespace,
        source,
        end,
        prefix,
        decls,
        push_scope,
    )?;
    let lang = super::scan::classify(&namespace, local);
    Ok(super::Tok::Open {
        tag: crate::dom::Tag {
            prefix: prefix.to_string(),
            local: local.to_string(),
            namespace,
            line,
            col,
            end_line,
        },
        lang,
        attrs,
    })
}

/// Xerces-worded well-formedness problem in an external XML document,
/// or `None` when the text is well-formed. Used for `<fx:XML
/// source="…">` files (`SyntaxAnalyzer.parseExternalXML`): mismatched
/// end tags report the unclosed element, EOF inside elements reports
/// the unterminated-entity message, and character data outside any
/// element reports the prolog message.
#[must_use]
pub fn xml_problem(text: &str) -> Option<String> {
    use quick_xml::events::Event;
    use quick_xml::{Reader, XmlVersion};

    let mut reader = Reader::from_str(text);
    reader.config_mut().trim_text(false);
    reader.config_mut().check_end_names = false;
    let mut stack: Vec<String> = Vec::new();
    let mut buf = Vec::new();
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                stack.push(e.name().into_inner().to_owned());
            }
            Ok(Event::End(e)) => {
                let name = e.name().into_inner().to_owned();
                match stack.pop() {
                    Some(top) if top == name => {}
                    Some(top) => {
                        return Some(format!(
                            "The element type \"{top}\" must be terminated by the matching end-tag \"</{top}>\"."
                        ));
                    }
                    None => {
                        return Some("Content is not allowed in prolog.".to_string());
                    }
                }
            }
            Ok(Event::Text(e)) => {
                if stack.is_empty() && !e.xml_content(XmlVersion::Implicit1_0).trim().is_empty() {
                    return Some("Content is not allowed in prolog.".to_string());
                }
            }
            Ok(Event::CData(e)) => {
                if stack.is_empty() && !e.xml_content(XmlVersion::Implicit1_0).trim().is_empty() {
                    return Some("Content is not allowed in prolog.".to_string());
                }
            }
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(error) => return Some(error.to_string()),
        }
        buf.clear();
    }
    if stack.is_empty() {
        None
    } else {
        Some("XML document structures must start and end within the same entity.".to_string())
    }
}
