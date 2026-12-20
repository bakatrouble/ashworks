//! Scanner: `MxmlScanner` port (SAX events classified by `findElementType`).

use quick_xml::events::BytesStart;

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
pub(super) fn split_qualified(name: &str) -> (String, String) {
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
pub(super) fn split_attributes(e: &BytesStart<'_>) -> Result<SplitAttrs, ParseError> {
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

/// One character-data segment (`Text`, `CData`, or `GeneralRef` event)
/// folded into the token stream with `MxmlScanner.characters`
/// coalescing (`MxmlScanner.java:755-832`): a run appends to the
/// previous CDATA token while the in-CDATA flag is unchanged, a
/// flag flip starts a new token, and a whitespace-only plain run
/// following a CDATA section is skipped without ending the section
/// (`:767-776`). `last` tracks the open section as
/// `(in_cdata, token index)`; the caller resets it at element
/// boundaries. Whitespace-only runs with no open section are
/// dropped (the `:786-805` skip, minus the SDK-22601
/// preserve-whitespace set the port does not model; a
/// whitespace-only CDATA section opening a token is dropped the
/// same way, matching the blessed goldens' generated-AS shape).
pub(super) fn push_text_segment(
    toks: &mut Vec<Tok>,
    last: &mut Option<(bool, usize)>,
    text: String,
    in_cdata: bool,
    line: u32,
    col: u32,
) {
    match *last {
        Some((flag, idx)) if flag == in_cdata => {
            if let Some(Tok::Text(prev, ..)) = toks.get_mut(idx) {
                prev.push_str(&text);
            }
        }
        // CDATA -> plain: whitespace-only runs are skipped and the
        // CDATA section stays open (`:767-776`); a non-whitespace
        // run starts a new plain token. The `None` arm is the same
        // gate for a section's first run (`:786-805`). A plain token
        // starting right after a CDATA section reports the locator
        // column of the section's closing `>` (one before the run's
        // first character) — probed: `'b' is not allowed to follow
        // 'a'` after `<![CDATA[a]]>b` sits at the `>` column.
        Some((true, _)) => {
            if !text.trim().is_empty() {
                push_fresh_text(
                    toks,
                    last,
                    text,
                    in_cdata,
                    line,
                    col.saturating_sub(1).max(1),
                );
            }
        }
        None => {
            if !text.trim().is_empty() {
                push_fresh_text(toks, last, text, in_cdata, line, col);
            }
        }
        // Plain -> CDATA: always a new token (`:778-781`).
        Some((false, _)) => push_fresh_text(toks, last, text, in_cdata, line, col),
    }
}

/// Append a new `Text` token and mark it the open section.
fn push_fresh_text(
    toks: &mut Vec<Tok>,
    last: &mut Option<(bool, usize)>,
    text: String,
    in_cdata: bool,
    line: u32,
    col: u32,
) {
    let idx = toks.len();
    toks.push(Tok::Text(text, line, col));
    *last = Some((in_cdata, idx));
}
