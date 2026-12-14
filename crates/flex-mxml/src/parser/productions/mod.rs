//! `Grammar.jj` productions (`parse_*`): tokens fused into DOM nodes.

use super::scan::Lang;
use super::{Cursor, Open, ParseError, Tok};
use crate::dom::{Attribute, Node, PrimitiveKind};

mod services;
mod structures;

use services::{parse_array_child, parse_model, parse_vector, parse_xml_like};
use structures::{
    ServiceKind, parse_definition, parse_design_layer, parse_http_service, parse_inline_component,
    parse_library, parse_private, parse_reparent, parse_service,
};

/// `parseApplicationComponent`: the document root.
pub(crate) fn parse_application_component(
    cursor: &mut Cursor,
    open: Open,
) -> Result<Node, ParseError> {
    let qual = open.tag.qualified();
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
                if let Some(node) = cursor.next_child(|c, o| parse_ui_child(c, o, &qual))? {
                    children.push(node);
                }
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
                if let Some(node) = cursor.next_child(|c, o| parse_ui_child(c, o, &qual))? {
                    children.push(node);
                }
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
fn parse_ui_child(cursor: &mut Cursor, open: Open, parent: &str) -> Result<Node, ParseError> {
    let qual = open.tag.qualified();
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
        Some(Lang::RemoteObject) => parse_service(cursor, open, ServiceKind::RemoteObject),
        Some(Lang::WebService) => parse_service(cursor, open, ServiceKind::WebService),
        Some(Lang::Operation) => parse_service(cursor, open, ServiceKind::Operation),
        Some(Lang::Method) => parse_service(cursor, open, ServiceKind::Method),
        Some(Lang::Arguments) => parse_service(cursor, open, ServiceKind::Arguments),
        Some(Lang::HttpService) => parse_http_service(cursor, open),
        Some(Lang::Request) => Err(ParseError::UnexpectedElement {
            qualified: qual,
            parent: parent.to_string(),
        }),
    }
}

/// `parseDeclarations`: service / faceless / UI children.
fn parse_declarations(cursor: &mut Cursor, open: &Open) -> Result<Node, ParseError> {
    let qual = open.tag.qualified();
    let mut children = Vec::new();
    loop {
        match cursor.peek() {
            None => return Err(ParseError::UnexpectedEnd),
            Some(Tok::Close { .. }) => break,
            Some(Tok::Text(_)) => {
                return Err(ParseError::UnexpectedText {
                    context: "parseDeclarations",
                });
            }
            Some(Tok::Open { .. }) => {
                if let Some(node) = cursor.next_child(|c, o| {
                    // The reference rejects `<fx:Binding>` under
                    // `Declarations` (`must be a child of the root tag`).
                    if o.lang == Some(Lang::Binding) {
                        return Err(ParseError::UnexpectedElement {
                            qualified: o.tag.qualified(),
                            parent: qual.clone(),
                        });
                    }
                    parse_ui_child(c, o, &qual)
                })? {
                    children.push(node);
                }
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
                if let Some(node) = cursor.next_child(|c, o| parse_ui_child(c, o, &qual))? {
                    children.push(node);
                }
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
            Some(Tok::Text(_)) => {
                if let Some(Tok::Text(t)) = cursor.toks.get(cursor.pos).cloned() {
                    cursor.pos += 1;
                    text.push_str(&t);
                }
            }
            Some(Tok::Open { .. }) => {
                let Some(child) = cursor.next_open() else {
                    return Err(ParseError::UnexpectedEnd);
                };
                return Err(ParseError::UnexpectedElementAt {
                    qualified: child.tag.qualified(),
                    parent: text.clone(),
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
        Some(Tok::Text(_)) => {
            return Err(ParseError::UnexpectedText {
                context: "parseBinding",
            });
        }
        Some(Tok::Open { .. }) => {
            let Some(child) = cursor.next_open() else {
                return Err(ParseError::UnexpectedEnd);
            };
            return Err(ParseError::UnexpectedElement {
                qualified: child.tag.qualified(),
                parent: qual.clone(),
            });
        }
        None => return Err(ParseError::UnexpectedEnd),
    }
    cursor.expect_close(&qual)?;
    Ok(Node::Binding { attributes: attrs })
}

/// `parseAnonymousObject`: generic elements as key/value maps, recursively.
pub(crate) fn parse_anonymous_object(cursor: &mut Cursor, open: Open) -> Result<Node, ParseError> {
    let qual = open.tag.qualified();
    if let Some(lang) = open.lang {
        return Err(ParseError::UnsupportedLanguage {
            element: qual,
            production: lang.production(),
        });
    }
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
    Ok(Node::Anonymous {
        tag: open.tag,
        attributes: open.attrs,
        children,
    })
}
