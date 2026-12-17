//! Service, data and structural language elements (`parseModel`,
//! `parseXML`/`parseXMLList`, `parseVector`, `parseArguments`,
//! `parseHTTPService`, `parseRequest`).
//!
//! Split from the `productions` root so each file stays under the
//! layout line cap; the `Grammar.jj` production mapping is unchanged.

use super::super::scan::Lang;
use super::super::{Cursor, Open, ParseError, Tok};
use super::groups::{parse_array, parse_state};
use super::structures::{parse_design_layer, parse_reparent};
use super::{invalid_token, parse_anonymous_object, parse_primitive, peek_open, text_token};
use crate::dom::{Node, PrimitiveKind};

/// `parseArray` children (`Grammar.jj:497-522`): CDATA, design layers,
/// primitives, nested arrays/vectors, UI components, reparent, state.
/// Anything else (Script/Binding/Model/…) is the JavaCC InvalidToken.
pub(super) fn parse_array_child(
    cursor: &mut Cursor,
    open: Open,
    parent_prev: &str,
) -> Result<Node, ParseError> {
    let qual = open.tag.qualified();
    let (line, col) = (open.tag.line, open.tag.col);
    match open.lang {
        None => super::parse_ui_component(cursor, open),
        Some(Lang::Array) => parse_array(cursor, open),
        Some(Lang::Vector) => parse_vector(cursor, open),
        Some(Lang::State) => parse_state(cursor, open),
        Some(Lang::Reparent) => parse_reparent(cursor, open),
        Some(Lang::DesignLayer) => parse_design_layer(cursor, open),
        Some(Lang::Str) => parse_primitive(cursor, open, PrimitiveKind::String),
        Some(Lang::Num) => parse_primitive(cursor, open, PrimitiveKind::Number),
        Some(Lang::Int) => parse_primitive(cursor, open, PrimitiveKind::Int),
        Some(Lang::UInt) => parse_primitive(cursor, open, PrimitiveKind::UInt),
        Some(Lang::Bool) => parse_primitive(cursor, open, PrimitiveKind::Boolean),
        Some(Lang::Class) => parse_primitive(cursor, open, PrimitiveKind::Class),
        Some(Lang::Func) => parse_primitive(cursor, open, PrimitiveKind::Function),
        Some(_) => Err(invalid_token(
            parent_prev.to_string(),
            format!("<{qual}>"),
            line,
            col,
        )),
    }
}

/// `parseModel` (`Grammar.jj:431-453`): CDATA, primitives, arrays,
/// vectors, anonymous objects. The CDATA alternative is exclusive:
/// character data and element children never mix (`Grammar.jj:439-447`
/// — one `<CDATA>` token, or the element repetition), so a second
/// kind raises the JavaCC `InvalidToken` at that token
/// (`InterfaceCompiler.java:556-582`).
pub(super) fn parse_model(cursor: &mut Cursor, open: Open) -> Result<Node, ParseError> {
    let qual = open.tag.qualified();
    let expected_lang = open.lang;
    let attrs = open.attrs;
    let mut children = Vec::new();
    let mut prev = format!("<{qual}>");
    let mut seen_text = false;
    let mut seen_element = false;
    loop {
        match cursor.peek() {
            None => return Err(ParseError::UnexpectedEnd),
            Some(Tok::Close { .. }) => break,
            Some(Tok::Text(..)) => {
                if let Some(Tok::Text(t, tline, tcol)) = cursor.toks.get(cursor.pos).cloned() {
                    if seen_element || seen_text {
                        return Err(invalid_token(prev.clone(), t, tline, tcol));
                    }
                    seen_text = true;
                    cursor.pos += 1;
                    prev.clone_from(&t);
                    children.push(Node::Text(t));
                }
            }
            Some(Tok::Open { .. }) => {
                let (child_qual, _, cline, ccol) = peek_open(cursor).unwrap_or_default();
                if seen_text {
                    return Err(invalid_token(
                        prev.clone(),
                        format!("<{child_qual}>"),
                        cline,
                        ccol,
                    ));
                }
                seen_element = true;
                let parent_prev = prev.clone();
                if let Some(node) = cursor.next_child(|c, o| match o.lang {
                    Some(Lang::Str) => parse_primitive(c, o, PrimitiveKind::String),
                    Some(Lang::Num) => parse_primitive(c, o, PrimitiveKind::Number),
                    Some(Lang::Int) => parse_primitive(c, o, PrimitiveKind::Int),
                    Some(Lang::UInt) => parse_primitive(c, o, PrimitiveKind::UInt),
                    Some(Lang::Bool) => parse_primitive(c, o, PrimitiveKind::Boolean),
                    Some(Lang::Class) => parse_primitive(c, o, PrimitiveKind::Class),
                    Some(Lang::Func) => parse_primitive(c, o, PrimitiveKind::Function),
                    Some(Lang::Array) => parse_array(c, o),
                    Some(Lang::Vector) => parse_vector(c, o),
                    _ => parse_anonymous_object(c, o, parent_prev),
                })? {
                    children.push(node);
                }
                prev = format!("</{child_qual}>");
            }
        }
    }
    cursor.expect_close(&qual, expected_lang)?;
    Ok(Node::Model {
        attributes: attrs,
        children,
        line: open.tag.line,
    })
}

/// `parseXML` / `parseXMLList` (`Grammar.jj:455-495`): one CDATA token
/// XOR anonymous-object elements, never mixed (same exclusive
/// alternative as `parseModel`); the builder validates root counts
/// for the element arm.
pub(super) fn parse_xml_like(
    cursor: &mut Cursor,
    open: Open,
    is_list: bool,
) -> Result<Node, ParseError> {
    let qual = open.tag.qualified();
    let expected_lang = open.lang;
    let attrs = open.attrs;
    let line = open.tag.line;
    let mut children = Vec::new();
    let mut prev = format!("<{qual}>");
    let mut seen_text = false;
    let mut seen_element = false;
    loop {
        match cursor.peek() {
            None => return Err(ParseError::UnexpectedEnd),
            Some(Tok::Close { .. }) => break,
            Some(Tok::Text(..)) => {
                if let Some(Tok::Text(t, tline, tcol)) = cursor.toks.get(cursor.pos).cloned() {
                    if seen_element || seen_text {
                        return Err(invalid_token(prev.clone(), t, tline, tcol));
                    }
                    seen_text = true;
                    cursor.pos += 1;
                    prev.clone_from(&t);
                    children.push(Node::Text(t));
                }
            }
            Some(Tok::Open { .. }) => {
                let (child_qual, _, cline, ccol) = peek_open(cursor).unwrap_or_default();
                if seen_text {
                    return Err(invalid_token(
                        prev.clone(),
                        format!("<{child_qual}>"),
                        cline,
                        ccol,
                    ));
                }
                seen_element = true;
                let parent_prev = prev.clone();
                if let Some(node) =
                    cursor.next_child(|c, o| parse_anonymous_object(c, o, parent_prev))?
                {
                    children.push(node);
                }
                prev = format!("</{child_qual}>");
            }
        }
    }
    cursor.expect_close(&qual, expected_lang)?;
    // Root-count validation is a builder rule (`XMLBuilder`), not a
    // parse rule: the node keeps all children here.
    if is_list {
        Ok(Node::XmlList {
            attributes: attrs,
            children,
            line,
        })
    } else {
        Ok(Node::Xml {
            attributes: attrs,
            children,
            line,
        })
    }
}

/// `parseVector`: array-shaped children (the builder checks `type` and
/// element assignability).
pub(super) fn parse_vector(cursor: &mut Cursor, open: Open) -> Result<Node, ParseError> {
    let qual = open.tag.qualified();
    let expected_lang = open.lang;
    // The reference requires `type` on every `Vector`
    // (`mxml.InterfaceCompiler.VectorTypeRequired`).
    if !open.attrs.iter().any(|a| a.name == "type") {
        return Err(ParseError::VectorTypeRequired {
            line: open.tag.line,
        });
    }
    let attrs = open.attrs;
    let line = open.tag.line;
    let mut children = Vec::new();
    let mut prev = format!("<{qual}>");
    loop {
        match cursor.peek() {
            None => return Err(ParseError::UnexpectedEnd),
            Some(Tok::Close { .. }) => break,
            Some(Tok::Text(..)) => {
                if let Some(Tok::Text(t, ..)) = cursor.toks.get(cursor.pos).cloned() {
                    cursor.pos += 1;
                    prev.clone_from(&t);
                    children.push(Node::Text(t));
                }
            }
            Some(Tok::Open { .. }) => {
                let child_qual = peek_open(cursor).map_or_else(String::new, |(q, ..)| q);
                let parent_prev = prev.clone();
                if let Some(node) =
                    cursor.next_child(|c, o| parse_array_child(c, o, &parent_prev))?
                {
                    children.push(node);
                }
                prev = format!("</{child_qual}>");
            }
        }
    }
    cursor.expect_close(&qual, expected_lang)?;
    Ok(Node::Vector {
        attributes: attrs,
        children,
        line,
    })
}

/// `parseArguments` (`Grammar.jj:760-784`): CDATA, primitives, arrays,
/// anonymous objects (order preserved for `RemoteObjectBuilder`).
/// CDATA is exclusive with elements (`Grammar.jj:768-779`), as in
/// `parseModel`.
pub(super) fn parse_arguments(cursor: &mut Cursor, open: Open) -> Result<Node, ParseError> {
    let qual = open.tag.qualified();
    let expected_lang = open.lang;
    let attrs = open.attrs;
    let mut children = Vec::new();
    let mut prev = format!("<{qual}>");
    let mut seen_text = false;
    let mut seen_element = false;
    loop {
        match cursor.peek() {
            None => return Err(ParseError::UnexpectedEnd),
            Some(Tok::Close { .. }) => break,
            Some(Tok::Text(..)) => {
                if let Some(Tok::Text(t, tline, tcol)) = cursor.toks.get(cursor.pos).cloned() {
                    if seen_element || seen_text {
                        return Err(invalid_token(prev.clone(), t, tline, tcol));
                    }
                    seen_text = true;
                    cursor.pos += 1;
                    prev.clone_from(&t);
                    children.push(Node::Text(t));
                }
            }
            Some(Tok::Open { .. }) => {
                let (child_qual, _, cline, ccol) = peek_open(cursor).unwrap_or_default();
                if seen_text {
                    return Err(invalid_token(
                        prev.clone(),
                        format!("<{child_qual}>"),
                        cline,
                        ccol,
                    ));
                }
                seen_element = true;
                let parent_prev = prev.clone();
                if let Some(node) = cursor.next_child(|c, o| match o.lang {
                    Some(Lang::Str) => parse_primitive(c, o, PrimitiveKind::String),
                    Some(Lang::Num) => parse_primitive(c, o, PrimitiveKind::Number),
                    Some(Lang::Int) => parse_primitive(c, o, PrimitiveKind::Int),
                    Some(Lang::UInt) => parse_primitive(c, o, PrimitiveKind::UInt),
                    Some(Lang::Bool) => parse_primitive(c, o, PrimitiveKind::Boolean),
                    Some(Lang::Class) => parse_primitive(c, o, PrimitiveKind::Class),
                    Some(Lang::Func) => parse_primitive(c, o, PrimitiveKind::Function),
                    Some(Lang::Array) => parse_array(c, o),
                    _ => parse_anonymous_object(c, o, parent_prev),
                })? {
                    children.push(node);
                }
                prev = format!("</{child_qual}>");
            }
        }
    }
    cursor.expect_close(&qual, expected_lang)?;
    Ok(Node::Arguments {
        attributes: attrs,
        children,
        line: open.tag.line,
    })
}

/// `parseHTTPService` (`Grammar.jj:868-885`): request / UI children.
pub(super) fn parse_http_service(cursor: &mut Cursor, open: Open) -> Result<Node, ParseError> {
    let qual = open.tag.qualified();
    let expected_lang = open.lang;
    let line = open.tag.line;
    let attrs = open.attrs;
    let mut children = Vec::new();
    let mut prev = format!("<{qual}>");
    loop {
        match cursor.peek() {
            None => return Err(ParseError::UnexpectedEnd),
            Some(Tok::Close { .. }) => break,
            Some(Tok::Text(..)) => {
                let (text, tline, tcol) = text_token(cursor).unwrap_or_default();
                return Err(invalid_token(prev, text, tline, tcol));
            }
            Some(Tok::Open { .. }) => {
                let child_qual = peek_open(cursor).map_or_else(String::new, |(q, ..)| q);
                let parent_prev = prev.clone();
                if let Some(node) = cursor.next_child(|c, o| match o.lang {
                    None => super::parse_ui_component(c, o),
                    Some(Lang::Request) => parse_request(c, o),
                    Some(_) => Err(invalid_token(
                        parent_prev,
                        format!("<{}>", o.tag.qualified()),
                        o.tag.line,
                        o.tag.col,
                    )),
                })? {
                    children.push(node);
                }
                prev = format!("</{child_qual}>");
            }
        }
    }
    cursor.expect_close(&qual, expected_lang)?;
    Ok(Node::HttpService {
        attributes: attrs,
        children,
        line,
    })
}

/// `parseRequest` (`Grammar.jj:838-861`): character data or
/// anonymous-object children, never mixed (`Grammar.jj:846-857`).
/// Attributes are kept (the scanner's `format="xml"` XMLNode split
/// and the analyzer attribute checks read them downstream,
/// `MxmlScanner.java:449-457`); the `format="xml"` arm is the same
/// production shape via `parseXML` (`Grammar.jj:455-473`).
pub(super) fn parse_request(cursor: &mut Cursor, open: Open) -> Result<Node, ParseError> {
    let qual = open.tag.qualified();
    let expected_lang = open.lang;
    let attrs = open.attrs;
    let line = open.tag.line;
    let mut children = Vec::new();
    let mut prev = format!("<{qual}>");
    let mut seen_text = false;
    let mut seen_element = false;
    loop {
        match cursor.peek() {
            None => return Err(ParseError::UnexpectedEnd),
            Some(Tok::Close { .. }) => break,
            Some(Tok::Text(..)) => {
                if let Some(Tok::Text(t, tline, tcol)) = cursor.toks.get(cursor.pos).cloned() {
                    if seen_element || seen_text {
                        return Err(invalid_token(prev.clone(), t, tline, tcol));
                    }
                    seen_text = true;
                    cursor.pos += 1;
                    prev.clone_from(&t);
                    children.push(Node::Text(t));
                }
            }
            Some(Tok::Open { .. }) => {
                let (child_qual, _, cline, ccol) = peek_open(cursor).unwrap_or_default();
                if seen_text {
                    return Err(invalid_token(
                        prev.clone(),
                        format!("<{child_qual}>"),
                        cline,
                        ccol,
                    ));
                }
                seen_element = true;
                let parent_prev = prev.clone();
                if let Some(node) =
                    cursor.next_child(|c, o| parse_anonymous_object(c, o, parent_prev))?
                {
                    children.push(node);
                }
                prev = format!("</{child_qual}>");
            }
        }
    }
    cursor.expect_close(&qual, expected_lang)?;
    Ok(Node::Request {
        attributes: attrs,
        children,
        line,
    })
}
