//! Service, data and structural language elements (`parseModel`,
//! `parseXML`/`parseXMLList`, `parseVector`, `parseLibrary`,
//! `parseDefinition`, `parsePrivate`, `parseDesignLayer`, `parseReparent`,
//! `parseInlineComponent`, shared service containers).
//!
//! Split from the `productions` root so each file stays under the
//! layout line cap; the `Grammar.jj` production mapping is unchanged.

use super::super::scan::Lang;
use super::super::{Cursor, Open, ParseError, Tok};
use super::{
    parse_anonymous_object, parse_array, parse_primitive, parse_state, parse_ui_component,
};
use crate::dom::{Node, PrimitiveKind};

/// `parseArray` children: nested arrays, vectors, models, states, primitives.
pub(super) fn parse_array_child(cursor: &mut Cursor, open: Open) -> Result<Node, ParseError> {
    let qual = open.tag.qualified();
    match open.lang {
        None => parse_ui_component(cursor, open),
        Some(Lang::Array) => parse_array(cursor, open),
        Some(Lang::Vector) => parse_vector(cursor, open),
        Some(Lang::Model) => parse_model(cursor, open),
        Some(Lang::State) => parse_state(cursor, open),
        Some(Lang::Str) => parse_primitive(cursor, open, PrimitiveKind::String),
        Some(Lang::Num) => parse_primitive(cursor, open, PrimitiveKind::Number),
        Some(Lang::Int) => parse_primitive(cursor, open, PrimitiveKind::Int),
        Some(Lang::UInt) => parse_primitive(cursor, open, PrimitiveKind::UInt),
        Some(Lang::Bool) => parse_primitive(cursor, open, PrimitiveKind::Boolean),
        Some(Lang::Class) => parse_primitive(cursor, open, PrimitiveKind::Class),
        Some(Lang::Func) => parse_primitive(cursor, open, PrimitiveKind::Function),
        Some(other) => Err(ParseError::UnsupportedLanguage {
            element: qual,
            production: other.production(),
        }),
    }
}

/// `parseModel`: anonymous-object children (like `parseRequest`).
pub(super) fn parse_model(cursor: &mut Cursor, open: Open) -> Result<Node, ParseError> {
    let qual = open.tag.qualified();
    let attrs = open.attrs;
    let mut children = Vec::new();
    loop {
        match cursor.peek() {
            None => return Err(ParseError::UnexpectedEnd),
            Some(Tok::Close { .. }) => break,
            Some(Tok::Text(_)) => {
                if let Some(Tok::Text(t)) = cursor.toks.get(cursor.pos).cloned() {
                    cursor.pos += 1;
                    children.push(Node::Text(t));
                }
            }
            Some(Tok::Open { .. }) => {
                if let Some(node) = cursor.next_child(parse_anonymous_object)? {
                    children.push(node);
                }
            }
        }
    }
    cursor.expect_close(&qual)?;
    Ok(Node::Model {
        attributes: attrs,
        children,
    })
}

/// `parseXML` / `parseXMLList`: raw XML content (text plus nested markup
/// kept as anonymous nodes; the builder validates root counts).
pub(super) fn parse_xml_like(
    cursor: &mut Cursor,
    open: Open,
    is_list: bool,
) -> Result<Node, ParseError> {
    let qual = open.tag.qualified();
    let attrs = open.attrs;
    let mut children = Vec::new();
    loop {
        match cursor.peek() {
            None => return Err(ParseError::UnexpectedEnd),
            Some(Tok::Close { .. }) => break,
            Some(Tok::Text(_)) => {
                if let Some(Tok::Text(t)) = cursor.toks.get(cursor.pos).cloned() {
                    cursor.pos += 1;
                    children.push(Node::Text(t));
                }
            }
            Some(Tok::Open { .. }) => {
                if let Some(node) = cursor.next_child(parse_anonymous_object)? {
                    children.push(node);
                }
            }
        }
    }
    cursor.expect_close(&qual)?;
    // Inline `<XML>` (no `source`) must carry exactly one root tag
    // (`mxml.builder.XMLBuilder.OnlyOneRootTag`); external sources are
    // resolved by the builder phase instead.
    if !is_list
        && !attrs.iter().any(|a| a.name == "source")
        && children
            .iter()
            .filter(|c| !matches!(c, Node::Text(_)))
            .count()
            != 1
    {
        return Err(ParseError::XmlSingleRoot);
    }
    if is_list {
        Ok(Node::XmlList {
            attributes: attrs,
            children,
        })
    } else {
        Ok(Node::Xml {
            attributes: attrs,
            children,
            line: open.tag.line,
        })
    }
}

/// `parseVector`: array-shaped children (the builder checks `type` and
/// element assignability).
pub(super) fn parse_vector(cursor: &mut Cursor, open: Open) -> Result<Node, ParseError> {
    let qual = open.tag.qualified();
    // The reference requires `type` on every `Vector`
    // (`mxml.InterfaceCompiler.VectorTypeRequired`).
    if !open.attrs.iter().any(|a| a.name == "type") {
        return Err(ParseError::VectorTypeRequired);
    }
    let attrs = open.attrs;
    let mut children = Vec::new();
    loop {
        match cursor.peek() {
            None => return Err(ParseError::UnexpectedEnd),
            Some(Tok::Close { .. }) => break,
            Some(Tok::Text(_)) => {
                if let Some(Tok::Text(t)) = cursor.toks.get(cursor.pos).cloned() {
                    cursor.pos += 1;
                    children.push(Node::Text(t));
                }
            }
            Some(Tok::Open { .. }) => {
                if let Some(node) = cursor.next_child(parse_array_child)? {
                    children.push(node);
                }
            }
        }
    }
    cursor.expect_close(&qual)?;
    Ok(Node::Vector {
        attributes: attrs,
        children,
    })
}
