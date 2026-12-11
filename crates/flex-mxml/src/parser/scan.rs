//! Scanner: `MxmlScanner` port (SAX events classified by `findElementType`).

use std::collections::HashMap;

use quick_xml::events::{BytesStart, Event};
use quick_xml::{Reader, XmlVersion};

use super::{ParseError, Tok};
use crate::dom::{Attribute, Tag};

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
/// Split one open tag's attributes into plain [`Attribute`]s and `xmlns`
/// declarations (shared by the `Start` and `Empty` arms).
fn split_attributes(
    e: &BytesStart<'_>,
) -> Result<(Vec<Attribute>, HashMap<String, String>), ParseError> {
    let mut attrs = Vec::new();
    let mut xmlns: HashMap<String, String> = HashMap::new();
    for a in e.attributes() {
        let a = a.map_err(|e| ParseError::Xml(e.to_string()))?;
        let key = a.key.as_ref().to_owned();
        let raw = a.value.into_owned();
        if key == "xmlns" {
            xmlns.insert(String::new(), raw);
        } else if let Some(prefix) = key.strip_prefix("xmlns:") {
            xmlns.insert(prefix.to_string(), raw);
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

/// 1-based line number of the last `<` at or before `end` (a tag's own
/// open bracket: attribute values cannot contain a raw `<`, so the nearest
/// one back from the event end opens this event's tag).
fn tag_line(source: &str, end: usize) -> u32 {
    let end = end.min(source.len());
    let start = source[..end].rfind('<').unwrap_or(0);
    u32::try_from(source[..start].matches('\n').count())
        .unwrap_or(u32::MAX)
        .saturating_add(1)
}

pub(crate) fn tokenize(source: &str) -> Result<Vec<Tok>, ParseError> {
    let mut reader = Reader::from_str(source);
    reader.config_mut().trim_text(false);

    // Namespace scope stack; each entry maps prefix ("" = default) to URI.
    let mut scopes: Vec<HashMap<String, String>> = vec![HashMap::new()];
    let resolve = |scopes: &[HashMap<String, String>], prefix: &str| -> String {
        scopes
            .iter()
            .rev()
            .find_map(|s| s.get(prefix))
            .cloned()
            .unwrap_or_default()
    };

    let mut toks = Vec::new();
    let mut buf = Vec::new();
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                let (prefix, local) = split_qualified(e.name().as_ref());
                let end = usize::try_from(reader.buffer_position()).unwrap_or(usize::MAX);
                let line = tag_line(source, end);
                let mut scope = scopes.last().cloned().unwrap_or_default();
                let (attrs, xmlns) = split_attributes(&e)?;
                scope.extend(xmlns);
                // Resolve against the scope *including* this element's own
                // declarations, then push it for the children.
                let namespace = scope.get(&prefix).cloned().unwrap_or_default();
                let lang = classify(&namespace, &local);
                scopes.push(scope);
                toks.push(Tok::Open {
                    tag: Tag {
                        prefix,
                        local,
                        namespace,
                        line,
                    },
                    lang,
                    attrs,
                });
            }
            Ok(Event::Empty(e)) => {
                let (prefix, local) = split_qualified(e.name().as_ref());
                let end = usize::try_from(reader.buffer_position()).unwrap_or(usize::MAX);
                let line = tag_line(source, end);
                let scope = scopes.last().cloned().unwrap_or_default();
                let (attrs, extra) = split_attributes(&e)?;
                let namespace = if extra.is_empty() {
                    resolve(&scopes, &prefix)
                } else {
                    let mut merged = scope.clone();
                    merged.extend(extra);
                    merged.get(&prefix).cloned().unwrap_or_default()
                };
                let qualified = if prefix.is_empty() {
                    local.clone()
                } else {
                    format!("{prefix}:{local}")
                };
                let lang = classify(&namespace, &local);
                toks.push(Tok::Open {
                    tag: Tag {
                        prefix,
                        local,
                        namespace,
                        line,
                    },
                    lang,
                    attrs,
                });
                toks.push(Tok::Close { qualified });
            }
            Ok(Event::End(e)) => {
                let qualified = e.name().as_ref().to_owned();
                scopes.pop();
                toks.push(Tok::Close { qualified });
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
            Ok(Event::Comment(_) | Event::Decl(_) | Event::PI(_) | Event::DocType(_)) => {}
            Ok(Event::GeneralRef(e)) => {
                let raw = e.into_inner().into_owned();
                let text = quick_xml::escape::unescape(&raw)
                    .map_err(|e| ParseError::Xml(e.to_string()))?
                    .into_owned();
                push_text(&mut toks, text);
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(normalize_xml_error(e.to_string())),
        }
        buf.clear();
    }
    Ok(toks)
}

/// Normalize the quick-xml ill-formed-document messages the corpus hits
/// to the Xerces wording the reference reports (`Grammar.jj` parity map
/// in `docs/workflow/spike-mxml-gen.md` §10.3): a mismatched end tag
/// (`expected `</A>`, but `</B>` was found`) becomes `MismatchedEnd`,
/// which renders the reference
/// `The element type "A" must be terminated by the matching end-tag
/// "</A>".` Anything else stays a passthrough `Xml` error.
fn normalize_xml_error(message: String) -> ParseError {
    if let Some((expected, found)) = mismatched_tags(&message) {
        return ParseError::MismatchedEnd { expected, found };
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
