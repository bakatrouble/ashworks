//! Scanner: `MxmlScanner` port (SAX events classified by `findElementType`).

use std::collections::HashMap;

use quick_xml::events::{BytesStart, Event};
use quick_xml::{Reader, XmlVersion};

use super::{ParseError, Tok};
use crate::dom::Attribute;

const MXML_2009: &str = "http://ns.adobe.com/mxml/2009";
const MXML_2006: &str = "http://www.adobe.com/2006/mxml";
const FXG_2008: &str = "http://ns.adobe.com/fxg/2008";
const SPARK: &str = "library://ns.adobe.com/flex/spark";
const MX: &str = "library://ns.adobe.com/flex/mx";

/// `SPECIAL_COMPONENT_TAGS` in `Grammar.jj`: component-namespace tags that
/// are language constructs, not components.
fn is_special_component_tag(local: &str) -> bool {
    matches!(
        local,
        "State"
            | "HTTPService"
            | "RemoteObject"
            | "WebService"
            | "method"
            | "arguments"
            | "operation"
            | "request"
    )
}

/// `MXML2009_NEW_TAGS`: absent from the 2006 language namespace.
fn is_mxml2009_new_tag(local: &str) -> bool {
    matches!(
        local,
        "Declarations" | "Definition" | "DesignLayer" | "Library" | "Private" | "Reparent"
    )
}

// ---------------------------------------------------------------------------
// Tokenizer (MxmlScanner equivalent).
// ---------------------------------------------------------------------------

/// A classified language element, i.e. one with its own `Grammar.jj`
/// token type (`START_SCRIPT`, `START_STATE`, …).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Lang {
    Script,
    Style,
    Metadata,
    Declarations,
    DesignLayer,
    Library,
    Private,
    Definition,
    Reparent,
    InlineComponent,
    Model,
    Xml,
    XmlList,
    Array,
    Vector,
    Binding,
    Str,
    Num,
    Int,
    UInt,
    Bool,
    Class,
    Func,
    State,
    HttpService,
    RemoteObject,
    WebService,
    Method,
    Arguments,
    Operation,
    Request,
}

impl Lang {
    /// The `Grammar.jj` production behind this tag, for error messages and
    /// the coverage table in `docs/workflow/spike-mxml.md`.
    pub(crate) fn production(self) -> &'static str {
        match self {
            Lang::Script => "parseScript",
            Lang::Style => "parseStyle",
            Lang::Metadata => "parseMetaData",
            Lang::Declarations => "parseDeclarations",
            Lang::DesignLayer => "parseDesignLayer",
            Lang::Library => "parseLibrary",
            Lang::Private => "parsePrivate",
            Lang::Definition => "parseDefinition",
            Lang::Reparent => "parseReparent",
            Lang::InlineComponent => "parseInlineComponent",
            Lang::Model => "parseModel",
            Lang::Xml => "parseXML",
            Lang::XmlList => "parseXMLList",
            Lang::Array => "parseArray",
            Lang::Vector => "parseVector",
            Lang::Binding => "parseBinding",
            Lang::Str => "parseString",
            Lang::Num => "parseNumber",
            Lang::Int => "parseInt",
            Lang::UInt => "parseUInt",
            Lang::Bool => "parseBoolean",
            Lang::Class => "parseClass",
            Lang::Func => "parseFunction",
            Lang::State => "parseState",
            Lang::HttpService => "parseHTTPService",
            Lang::RemoteObject => "parseRemoteObject",
            Lang::WebService => "parseWebService",
            Lang::Method => "parseMethod",
            Lang::Arguments => "parseArguments",
            Lang::Operation => "parseOperation",
            Lang::Request => "parseRequest",
        }
    }
}

/// `Parser.findElementType` port: (namespace URI, local name) → language
/// tag or generic component (`START_ELEMENT`).
pub(crate) fn classify(namespace: &str, local: &str) -> Option<Lang> {
    // Order mirrors the Java if/else chain.
    if namespace == MXML_2009 && !is_special_component_tag(local) {
        lang_by_local_name(local)
    } else if namespace == MXML_2006 && !is_mxml2009_new_tag(local) {
        // `State` etc. stay reachable here: the 2006 branch only excludes
        // the 2009-new tags, and `State` is a token image.
        lang_by_local_name(local).filter(|l| {
            !matches!(
                l,
                Lang::Declarations
                    | Lang::DesignLayer
                    | Lang::Library
                    | Lang::Private
                    | Lang::Definition
                    | Lang::Reparent
            )
        })
    } else if namespace == FXG_2008 {
        match local {
            "Definition" => Some(Lang::Definition),
            "Library" => Some(Lang::Library),
            "Private" => Some(Lang::Private),
            _ => None,
        }
    } else if (namespace == SPARK || namespace == MX) && is_special_component_tag(local) {
        lang_by_local_name(local)
    } else {
        None
    }
}

fn lang_by_local_name(local: &str) -> Option<Lang> {
    Some(match local {
        "Script" => Lang::Script,
        "Style" => Lang::Style,
        "Metadata" => Lang::Metadata,
        "Declarations" => Lang::Declarations,
        "DesignLayer" => Lang::DesignLayer,
        "Library" => Lang::Library,
        "Private" => Lang::Private,
        "Definition" => Lang::Definition,
        "Reparent" => Lang::Reparent,
        "Component" => Lang::InlineComponent,
        "Model" => Lang::Model,
        "XML" => Lang::Xml,
        "XMLList" => Lang::XmlList,
        "Array" => Lang::Array,
        "Vector" => Lang::Vector,
        "Binding" => Lang::Binding,
        "String" => Lang::Str,
        "Number" => Lang::Num,
        "int" => Lang::Int,
        "uint" => Lang::UInt,
        "Boolean" => Lang::Bool,
        "Class" => Lang::Class,
        "Function" => Lang::Func,
        "State" => Lang::State,
        "HTTPService" => Lang::HttpService,
        "RemoteObject" => Lang::RemoteObject,
        "WebService" => Lang::WebService,
        "method" => Lang::Method,
        "arguments" => Lang::Arguments,
        "operation" => Lang::Operation,
        "request" => Lang::Request,
        _ => return None,
    })
}

/// Split `prefix:local` (or bare `local`) off a qualified element name.
fn split_qualified(name: &str) -> (String, String) {
    match name.split_once(':') {
        Some((prefix, local)) => (prefix.to_string(), local.to_string()),
        None => (String::new(), name.to_string()),
    }
}

/// `MxmlScanner` port: SAX event stream → classified tokens. Whitespace-only
/// character data between elements is dropped; everything else (including
/// real `<![CDATA[ ]]>` sections) becomes `Text`.
/// `split_attributes` result: plain attributes plus ordered `xmlns`
/// declarations.
type SplitAttrs = (Vec<Attribute>, Vec<(String, String)>);

/// Split one open tag's attributes into plain [`Attribute`]s and ordered
/// `xmlns` declarations (shared by the `Start` and `Empty` arms; order
/// matters for the language-namespace conflict check).
fn split_attributes(e: &BytesStart<'_>) -> Result<SplitAttrs, ParseError> {
    let mut attrs = Vec::new();
    let mut xmlns: Vec<(String, String)> = Vec::new();
    for a in e.attributes() {
        let a = a.map_err(|e| ParseError::Xml(e.to_string()))?;
        let key = a.key.as_ref().to_owned();
        let raw = a.value.into_owned();
        if key == "xmlns" {
            xmlns.push((String::new(), raw));
        } else if let Some(prefix) = key.strip_prefix("xmlns:") {
            xmlns.push((prefix.to_string(), raw));
        } else {
            let value = quick_xml::escape::unescape(&raw)
                .map_err(|e| ParseError::Xml(e.to_string()))?
                .into_owned();
            attrs.push(Attribute { name: key, value });
        }
    }
    Ok((attrs, xmlns))
}

/// Character data becomes a `Text` token unless it is whitespace-only
/// (shared by the `Text`, `CData`, and `GeneralRef` arms).
fn push_text(toks: &mut Vec<Tok>, text: String) {
    if !text.trim().is_empty() {
        toks.push(Tok::Text(text));
    }
}

/// `tokenize` output: tokens, language namespace, PI payloads.
pub(crate) type TokenizeOut = (Vec<Tok>, Option<String>, Vec<String>);

pub(crate) fn tokenize(source: &str) -> Result<TokenizeOut, ParseError> {
    if let Some(error) = super::checks::leading_xml_pi_error(source) {
        return Err(error);
    }
    let mut reader = Reader::from_str(source);
    reader.config_mut().trim_text(false);
    // End-name checking stays off: the productions detect mismatched
    // closes themselves (`expect_close`), and leaf-text elements
    // (Style/Script) must surface child elements as tokens so the
    // grammar can reject them with the reference InvalidToken wording
    // (`flex2/compiler/mxml/InterfaceCompiler.java:2358`)
    // instead of a scanner mismatch.
    reader.config_mut().check_end_names = false;

    // Namespace scope stack; each entry maps prefix ("" = default) to URI.
    let mut scopes: Vec<HashMap<String, String>> = vec![HashMap::new()];
    // First language namespace seen (`MxmlScanner.languageNamespace`).
    let mut language_namespace: Option<String> = None;

    let mut toks = Vec::new();
    let mut pi_warnings: Vec<String> = Vec::new();
    let mut buf = Vec::new();
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                let (prefix, local) = split_qualified(e.name().as_ref());
                let end = usize::try_from(reader.buffer_position()).unwrap_or(usize::MAX);
                let (attrs, xmlns) = split_attributes(&e)?;
                toks.push(super::checks::register_open(
                    &mut scopes,
                    &mut language_namespace,
                    source,
                    end,
                    &prefix,
                    &local,
                    attrs,
                    &xmlns,
                    true,
                )?);
            }
            Ok(Event::Empty(e)) => {
                let (prefix, local) = split_qualified(e.name().as_ref());
                let end = usize::try_from(reader.buffer_position()).unwrap_or(usize::MAX);
                let (attrs, extra) = split_attributes(&e)?;
                let qualified = if prefix.is_empty() {
                    local.clone()
                } else {
                    format!("{prefix}:{local}")
                };
                toks.push(super::checks::register_open(
                    &mut scopes,
                    &mut language_namespace,
                    source,
                    end,
                    &prefix,
                    &local,
                    attrs,
                    &extra,
                    false,
                )?);
                let (line, col) = super::checks::tag_position(source, end);
                toks.push(Tok::Close {
                    qualified,
                    line,
                    col,
                });
            }
            Ok(Event::End(e)) => {
                let qualified = e.name().as_ref().to_owned();
                let end = usize::try_from(reader.buffer_position()).unwrap_or(usize::MAX);
                let (line, col) = super::checks::tag_position(source, end);
                scopes.pop();
                toks.push(Tok::Close {
                    qualified,
                    line,
                    col,
                });
            }
            Ok(Event::Text(e)) => {
                push_text(
                    &mut toks,
                    e.xml_content(XmlVersion::Implicit1_0).into_owned(),
                );
            }
            Ok(Event::CData(e)) => {
                push_text(
                    &mut toks,
                    e.xml_content(XmlVersion::Implicit1_0).into_owned(),
                );
            }
            Ok(Event::PI(e)) => {
                // `MxmlScanner.processingInstruction`: warn + ignore
                // (the `<?xml …?>` declaration arrives as `Event::Decl`).
                pi_warnings.push(e.content().trim_start().to_string());
            }
            Ok(Event::Comment(_) | Event::Decl(_) | Event::DocType(_)) => {}
            Ok(Event::GeneralRef(e)) => {
                let raw = e.into_inner().into_owned();
                let text = quick_xml::escape::unescape(&raw)
                    .map_err(|e| ParseError::Xml(e.to_string()))?
                    .into_owned();
                push_text(&mut toks, text);
            }
            Ok(Event::Eof) => break,
            Err(e) => {
                let end = usize::try_from(reader.buffer_position()).unwrap_or(usize::MAX);
                return Err(normalize_xml_error(e.to_string(), source, end));
            }
        }
        buf.clear();
    }
    Ok((toks, language_namespace, pi_warnings))
}

/// Normalize the quick-xml ill-formed-document messages the corpus hits
/// to the Xerces wording the reference reports (`Grammar.jj` parity map
/// in `docs/workflow/spike-mxml-gen.md` §10.3): a mismatched end tag
/// (`expected `</A>`, but `</B>` was found`) becomes `MismatchedEnd`,
/// which renders the reference's localized (single-quoted)
/// `The element type 'A' must be terminated by the matching end-tag
/// '</A>'.` Anything else stays a passthrough `Xml` error.
fn normalize_xml_error(message: String, source: &str, end: usize) -> ParseError {
    if let Some((expected, found)) = mismatched_tags(&message) {
        // Xerces locates the error at the end-tag name (just past `</`
        // of the offending tag, the last `<` before the error offset).
        let (line, col) = super::checks::tag_position(source, end);
        return ParseError::MismatchedEnd {
            expected,
            found,
            line,
            col: col.saturating_add(2),
        };
    }
    ParseError::Xml(message)
}

/// Extract `(expected, found)` qualified tag names from a quick-xml
/// `expected `</A>`, but `</B>` was found` message.
fn mismatched_tags(message: &str) -> Option<(String, String)> {
    let rest = message.split("expected `</").nth(1)?;
    let (expected, rest) = rest.split_once(">`")?;
    let rest = rest.split("but `</").nth(1)?;
    let (found, _) = rest.split_once(">`")?;
    if expected.is_empty() || found.is_empty() {
        return None;
    }
    Some((expected.to_string(), found.to_string()))
}
