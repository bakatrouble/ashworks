//! `Grammar.jj` productions (`parse_*`): tokens fused into DOM nodes.

use super::scan::Lang;
use super::{Cursor, Open, ParseError, Tok};
use crate::dom::{Attribute, Node, PrimitiveKind};

mod services;
mod structures;

use services::{
    parse_arguments, parse_array_child, parse_http_service, parse_model, parse_vector,
    parse_xml_like,
};

/// JavaCC `InvalidToken` at the following token (`InterfaceCompiler.java:578`).
pub(super) fn invalid_token(parent: String, child: String, line: u32, col: u32) -> ParseError {
    ParseError::InvalidToken {
        parent,
        child,
        line,
        col,
    }
}

/// `(qualified, lang, line, col)` of the open token at the cursor.
pub(super) fn peek_open(cursor: &Cursor) -> Option<(String, Option<Lang>, u32, u32)> {
    match cursor.peek() {
        Some(Tok::Open { tag, lang, .. }) => Some((tag.qualified(), *lang, tag.line, tag.col)),
        _ => None,
    }
}

/// The JavaCC previous-token image after consuming character data.
pub(super) fn text_token(cursor: &Cursor) -> Option<(String, u32, u32)> {
    match cursor.toks.get(cursor.pos) {
        Some(Tok::Text(text, line, col)) => Some((text.clone(), *line, *col)),
        _ => None,
    }
}
use structures::{
    ServiceKind, parse_definition, parse_design_layer, parse_inline_component, parse_library,
    parse_private, parse_reparent, parse_service,
};

/// `parseApplicationComponent`: the document root.
pub(crate) fn parse_application_component(
    cursor: &mut Cursor,
    open: Open,
) -> Result<Node, ParseError> {
    let qual = open.tag.qualified();
    let mut children = Vec::new();
    let mut prev = format!("<{qual}>");
    loop {
        match cursor.peek() {
            None => return Err(ParseError::UnexpectedEnd),
            Some(Tok::Close { .. }) => break,
            Some(Tok::Text(..)) => {
                if let Some(Tok::Text(t, ..)) = cursor.toks.get(cursor.pos).cloned() {
                    cursor.pos += 1;
                    prev = t.clone();
                    children.push(Node::Text(t));
                }
            }
            Some(Tok::Open { .. }) => {
                let child_qual = peek_open(cursor).map_or_else(String::new, |(q, ..)| q);
                if let Some(node) =
                    cursor.next_child(|c, o| parse_ui_child(c, o, prev.clone(), true))?
                {
                    children.push(node);
                }
                prev = format!("</{child_qual}>");
            }
        }
    }
    cursor.expect_close(&qual)?;
    Ok(Node::Application {
        tag: open.tag,
        attributes: open.attrs,
        children,
    })
}

/// `parseUIComponent`: a generic nested component.
fn parse_ui_component(cursor: &mut Cursor, open: Open) -> Result<Node, ParseError> {
    let qual = open.tag.qualified();
    let mut children = Vec::new();
    let mut prev = format!("<{qual}>");
    loop {
        match cursor.peek() {
            None => return Err(ParseError::UnexpectedEnd),
            Some(Tok::Close { .. }) => break,
            Some(Tok::Text(..)) => {
                if let Some(Tok::Text(t, ..)) = cursor.toks.get(cursor.pos).cloned() {
                    cursor.pos += 1;
                    prev = t.clone();
                    children.push(Node::Text(t));
                }
            }
            Some(Tok::Open { .. }) => {
                let child_qual = peek_open(cursor).map_or_else(String::new, |(q, ..)| q);
                if let Some(node) =
                    cursor.next_child(|c, o| parse_ui_child(c, o, prev.clone(), false))?
                {
                    children.push(node);
                }
                prev = format!("</{child_qual}>");
            }
        }
    }
    cursor.expect_close(&qual)?;
    Ok(Node::Component {
        tag: open.tag,
        attributes: open.attrs,
        children,
    })
}

/// One child in a `parseApplicationComponent` / `parseUIComponent` /
/// `parseState` position: CDATA, language tags, declarations, services,
/// faceless values, or a nested UI component.
fn parse_ui_child(
    cursor: &mut Cursor,
    open: Open,
    parent_prev: String,
    allow_service: bool,
) -> Result<Node, ParseError> {
    let qual = open.tag.qualified();
    let (line, col) = (open.tag.line, open.tag.col);
    let invalid = |parent_prev: String| invalid_token(parent_prev, format!("<{qual}>"), line, col);
    match open.lang {
        None => parse_ui_component(cursor, open),
        Some(Lang::Script) => {
            let line = open.tag.line;
            parse_leaf_text(cursor, open).map(|(attrs, text)| Node::Script {
                attributes: attrs,
                text,
                line,
            })
        }
        Some(Lang::Style) => {
            let line = open.tag.line;
            parse_leaf_text(cursor, open).map(|(attrs, text)| Node::Style {
                attributes: attrs,
                text,
                line,
            })
        }
        Some(Lang::Metadata) => parse_leaf_text(cursor, open).map(|(attrs, text)| Node::Metadata {
            attributes: attrs,
            text,
        }),
        Some(Lang::Declarations) => parse_declarations(cursor, &open),
        Some(Lang::State) => parse_state(cursor, open),
        Some(Lang::Array) => parse_array(cursor, open),
        Some(Lang::Str) => parse_primitive(cursor, open, PrimitiveKind::String),
        Some(Lang::Num) => parse_primitive(cursor, open, PrimitiveKind::Number),
        Some(Lang::Int) => parse_primitive(cursor, open, PrimitiveKind::Int),
        Some(Lang::UInt) => parse_primitive(cursor, open, PrimitiveKind::UInt),
        Some(Lang::Bool) => parse_primitive(cursor, open, PrimitiveKind::Boolean),
        Some(Lang::Class) => parse_primitive(cursor, open, PrimitiveKind::Class),
        Some(Lang::Func) => parse_primitive(cursor, open, PrimitiveKind::Function),
        Some(Lang::Binding) => parse_binding(cursor, open),
        Some(Lang::Model) => parse_model(cursor, open),
        Some(Lang::Xml) => parse_xml_like(cursor, open, false),
        Some(Lang::XmlList) => parse_xml_like(cursor, open, true),
        Some(Lang::Vector) => parse_vector(cursor, open),
        Some(Lang::Library) => parse_library(cursor, &open),
        Some(Lang::Definition) => parse_definition(cursor, open),
        Some(Lang::Private) => parse_private(cursor, &open),
        Some(Lang::DesignLayer) => parse_design_layer(cursor, open),
        Some(Lang::Reparent) => parse_reparent(cursor, open),
        Some(Lang::InlineComponent) => parse_inline_component(cursor, open),
        Some(Lang::RemoteObject) if allow_service => {
            parse_service(cursor, open, ServiceKind::RemoteObject)
        }
        Some(Lang::WebService) if allow_service => {
            parse_service(cursor, open, ServiceKind::WebService)
        }
        Some(Lang::Operation) if allow_service => {
            parse_service(cursor, open, ServiceKind::Operation)
        }
        Some(Lang::Method) if allow_service => parse_service(cursor, open, ServiceKind::Method),
        Some(Lang::Arguments) if allow_service => parse_arguments(cursor, open),
        Some(Lang::HttpService) if allow_service => parse_http_service(cursor, open),
        // Service productions are not UI-component children
        // (`parseUIComponent`, `Grammar.jj:251-273`); `<mx:request>`
        // reaches here only inside a service lex state nested in UI.
        Some(
            Lang::RemoteObject
            | Lang::WebService
            | Lang::Operation
            | Lang::Method
            | Lang::Arguments
            | Lang::HttpService
            | Lang::Request,
        ) => Err(invalid(parent_prev)),
    }
}

/// `parseDeclarations`: service / faceless / UI children.
fn parse_declarations(cursor: &mut Cursor, open: &Open) -> Result<Node, ParseError> {
    let qual = open.tag.qualified();
    let mut children = Vec::new();
    let mut prev = format!("<{qual}>");
    loop {
        match cursor.peek() {
            None => return Err(ParseError::UnexpectedEnd),
            Some(Tok::Close { .. }) => break,
            Some(Tok::Text(..)) => {
                let (text, line, col) = text_token(cursor).unwrap_or_default();
                return Err(invalid_token(prev, text, line, col));
            }
            Some(Tok::Open { .. }) => {
                let Some((child_qual, child_lang, child_line, child_col)) = peek_open(cursor)
                else {
                    return Err(ParseError::UnexpectedEnd);
                };
                // `parseDeclarations` (`Grammar.jj:311-332`) admits no
                // language components (Script/Style/Metadata).
                if matches!(
                    child_lang,
                    Some(Lang::Script | Lang::Style | Lang::Metadata)
                ) {
                    return Err(invalid_token(
                        prev,
                        format!("<{child_qual}>"),
                        child_line,
                        child_col,
                    ));
                }
                // The grammar admits `parseBinding` here
                // (`parseFacelessComponent`, `Grammar.jj:399`); the
                // builder rejects it (`DocumentBuilder.java:767`).
                if child_lang == Some(Lang::Binding) {
                    return Err(ParseError::BindingInDeclarations {
                        image: format!("<{child_qual}>"),
                        line: child_line,
                    });
                }
                if let Some(node) =
                    cursor.next_child(|c, o| parse_ui_child(c, o, prev.clone(), true))?
                {
                    children.push(node);
                }
                prev = format!("</{child_qual}>");
            }
        }
    }
    cursor.expect_close(&qual)?;
    Ok(Node::Declarations { children })
}

/// `parseState`: design-layer / faceless / UI children (spike subset).
fn parse_state(cursor: &mut Cursor, open: Open) -> Result<Node, ParseError> {
    let qual = open.tag.qualified();
    let line = open.tag.line;
    // The reference requires `name` on every `State`
    // (`mxml.InterfaceCompiler.StateNameRequired`).
    if !open.attrs.iter().any(|a| a.name == "name") {
        return Err(ParseError::StateNameRequired { line });
    }
    let attrs = open.attrs;
    let mut children = Vec::new();
    let mut prev = format!("<{qual}>");
    loop {
        match cursor.peek() {
            None => return Err(ParseError::UnexpectedEnd),
            Some(Tok::Close { .. }) => break,
            Some(Tok::Text(..)) => {
                // `parseState` (`Grammar.jj:409-429`) admits no CDATA.
                let (text, tline, tcol) = text_token(cursor).unwrap_or_default();
                return Err(invalid_token(prev, text, tline, tcol));
            }
            Some(Tok::Open { .. }) => {
                let Some((child_qual, child_lang, child_line, child_col)) = peek_open(cursor)
                else {
                    return Err(ParseError::UnexpectedEnd);
                };
                if matches!(
                    child_lang,
                    Some(Lang::Script | Lang::Style | Lang::Metadata)
                ) {
                    return Err(invalid_token(
                        prev,
                        format!("<{child_qual}>"),
                        child_line,
                        child_col,
                    ));
                }
                if let Some(node) =
                    cursor.next_child(|c, o| parse_ui_child(c, o, prev.clone(), false))?
                {
                    children.push(node);
                }
                prev = format!("</{child_qual}>");
            }
        }
    }
    cursor.expect_close(&qual)?;
    Ok(Node::State {
        attributes: attrs,
        children,
        line,
    })
}

/// `parseArray`: CDATA / primitives / nested arrays / UI children.
fn parse_array(cursor: &mut Cursor, open: Open) -> Result<Node, ParseError> {
    let qual = open.tag.qualified();
    let attrs = open.attrs;
    let mut children = Vec::new();
    let mut prev = format!("<{qual}>");
    loop {
        match cursor.peek() {
            None => return Err(ParseError::UnexpectedEnd),
            Some(Tok::Close { .. }) => break,
            Some(Tok::Text(..)) => {
                if let Some(Tok::Text(t, ..)) = cursor.toks.get(cursor.pos).cloned() {
                    cursor.pos += 1;
                    prev = t.clone();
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
    cursor.expect_close(&qual)?;
    Ok(Node::Array {
        attributes: attrs,
        children,
    })
}

/// Leaf language elements with optional character data
/// (`parseScript` / `parseStyle` / `parseMetaData` / primitives).
fn parse_leaf_text(
    cursor: &mut Cursor,
    open: Open,
) -> Result<(Vec<Attribute>, String), ParseError> {
    let qual = open.tag.qualified();
    let attrs = open.attrs;
    let mut text = String::new();
    loop {
        match cursor.peek() {
            None => return Err(ParseError::UnexpectedEnd),
            Some(Tok::Close { .. }) => break,
            Some(Tok::Text(..)) => {
                if let Some(Tok::Text(t, ..)) = cursor.toks.get(cursor.pos).cloned() {
                    cursor.pos += 1;
                    text.push_str(&t);
                }
            }
            Some(Tok::Open { .. }) => {
                let Some(child) = cursor.next_open() else {
                    return Err(ParseError::UnexpectedEnd);
                };
                // Previous JavaCC token: the accumulated character data,
                // or the leaf's own start tag when no text preceded.
                let parent = if text.is_empty() {
                    format!("<{qual}>")
                } else {
                    text.clone()
                };
                return Err(ParseError::UnexpectedElementAt {
                    qualified: child.tag.qualified(),
                    parent,
                    line: child.tag.line,
                    col: child.tag.col,
                });
            }
        }
    }
    cursor.expect_close(&qual)?;
    Ok((attrs, text))
}

fn parse_primitive(
    cursor: &mut Cursor,
    open: Open,
    kind: PrimitiveKind,
) -> Result<Node, ParseError> {
    let line = open.tag.line;
    parse_leaf_text(cursor, open).map(|(attributes, text)| Node::Primitive {
        kind,
        attributes,
        text,
        line,
    })
}

/// `parseBinding`: always empty.
fn parse_binding(cursor: &mut Cursor, open: Open) -> Result<Node, ParseError> {
    let qual = open.tag.qualified();
    let attrs = open.attrs;
    match cursor.peek() {
        Some(Tok::Close { .. }) => {}
        Some(Tok::Text(..)) => {
            let (text, tline, tcol) = text_token(cursor).unwrap_or_default();
            return Err(invalid_token(format!("<{qual}>"), text, tline, tcol));
        }
        Some(Tok::Open { .. }) => {
            let Some(child) = cursor.next_open() else {
                return Err(ParseError::UnexpectedEnd);
            };
            return Err(invalid_token(
                format!("<{qual}>"),
                format!("<{}>", child.tag.qualified()),
                child.tag.line,
                child.tag.col,
            ));
        }
        None => return Err(ParseError::UnexpectedEnd),
    }
    cursor.expect_close(&qual)?;
    Ok(Node::Binding { attributes: attrs })
}

/// `parseAnonymousObject`: generic elements as key/value maps, recursively.
/// `parent_prev` is the JavaCC previous-token image in the enclosing
/// production, named when this element is a language tag (only generic
/// START_ELEMENT tokens are admitted here, `Grammar.jj:564-583`).
pub(crate) fn parse_anonymous_object(
    cursor: &mut Cursor,
    open: Open,
    parent_prev: String,
) -> Result<Node, ParseError> {
    let qual = open.tag.qualified();
    if open.lang.is_some() {
        return Err(invalid_token(
            parent_prev,
            format!("<{qual}>"),
            open.tag.line,
            open.tag.col,
        ));
    }
    let mut children = Vec::new();
    let mut prev = format!("<{qual}>");
    loop {
        match cursor.peek() {
            None => return Err(ParseError::UnexpectedEnd),
            Some(Tok::Close { .. }) => break,
            Some(Tok::Text(..)) => {
                if let Some(Tok::Text(t, ..)) = cursor.toks.get(cursor.pos).cloned() {
                    cursor.pos += 1;
                    prev = t.clone();
                    children.push(Node::Text(t));
                }
            }
            Some(Tok::Open { .. }) => {
                let child_qual = peek_open(cursor).map_or_else(String::new, |(q, ..)| q);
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
    cursor.expect_close(&qual)?;
    Ok(Node::Anonymous {
        tag: open.tag,
        attributes: open.attrs,
        children,
    })
}
