//! Structural language elements (`parseLibrary`, `parseDefinition`,
//! `parsePrivate`, `parseDesignLayer`, `parseReparent`,
//! `parseInlineComponent`, shared service containers).
//!
//! Split from `services` so each file stays under the layout line cap.

use super::super::scan::Lang;
use super::super::{Cursor, Open, ParseError, Tok};
use super::{parse_anonymous_object, parse_ui_child, parse_ui_component};
use crate::dom::Node;

/// Which service wrapper is being parsed (all share the request/operation
/// child shape; only the DOM variant differs).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ServiceKind {
    RemoteObject,
    WebService,
    Operation,
    Method,
    Arguments,
}

/// `parseLibrary`: definition children (validated by the builder phase).
pub(super) fn parse_library(cursor: &mut Cursor, open: &Open) -> Result<Node, ParseError> {
    let qual = open.tag.qualified();
    let mut children = Vec::new();
    loop {
        match cursor.peek() {
            None => return Err(ParseError::UnexpectedEnd),
            Some(Tok::Close { .. }) => break,
            Some(Tok::Text(_)) => {
                return Err(ParseError::UnexpectedText {
                    context: "parseLibrary",
                });
            }
            Some(Tok::Open { .. }) => {
                if let Some(node) = cursor.next_child(|c, o| parse_ui_child(c, o, &qual))? {
                    children.push(node);
                }
            }
        }
    }
    cursor.expect_close(&qual)?;
    Ok(Node::Library { children })
}

/// `parseDefinition`: one component child (builder checks name/count).
pub(super) fn parse_definition(cursor: &mut Cursor, open: Open) -> Result<Node, ParseError> {
    let qual = open.tag.qualified();
    let attrs = open.attrs;
    // `SyntaxAnalyzer.analyze(DefinitionNode)`: a Definition must carry
    // a non-blank `name` attribute.
    if !attrs
        .iter()
        .any(|a| a.name == "name" && !a.value.trim().is_empty())
    {
        return Err(ParseError::DefinitionNameRequired {
            line: open.tag.line,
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
                    if !t.trim().is_empty() {
                        children.push(Node::Text(t));
                    }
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
    Ok(Node::Definition {
        attributes: attrs,
        children,
    })
}

/// `parsePrivate`: component children.
pub(super) fn parse_private(cursor: &mut Cursor, open: &Open) -> Result<Node, ParseError> {
    let qual = open.tag.qualified();
    let mut children = Vec::new();
    loop {
        match cursor.peek() {
            None => return Err(ParseError::UnexpectedEnd),
            Some(Tok::Close { .. }) => break,
            Some(Tok::Text(_)) => {
                if let Some(Tok::Text(t)) = cursor.toks.get(cursor.pos).cloned() {
                    cursor.pos += 1;
                    if !t.trim().is_empty() {
                        children.push(Node::Text(t));
                    }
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
    Ok(Node::Private { children })
}

/// `parseDesignLayer`: layer attributes plus UI children.
pub(super) fn parse_design_layer(cursor: &mut Cursor, open: Open) -> Result<Node, ParseError> {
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
                if let Some(node) = cursor.next_child(|c, o| parse_ui_child(c, o, &qual))? {
                    children.push(node);
                }
            }
        }
    }
    cursor.expect_close(&qual)?;
    Ok(Node::DesignLayer {
        attributes: attrs,
        children,
    })
}

/// `parseReparent`: always empty (attributes carry target/states).
pub(super) fn parse_reparent(cursor: &mut Cursor, open: Open) -> Result<Node, ParseError> {
    let qual = open.tag.qualified();
    let attrs = open.attrs;
    match cursor.peek() {
        Some(Tok::Close { .. }) => {}
        Some(Tok::Text(_)) => {
            return Err(ParseError::UnexpectedText {
                context: "parseReparent",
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
    Ok(Node::Reparent {
        attributes: attrs,
        children: Vec::new(),
        line: open.tag.line,
    })
}

/// `parseInlineComponent`: exactly one component child (builder validates).
pub(super) fn parse_inline_component(cursor: &mut Cursor, open: Open) -> Result<Node, ParseError> {
    let qual = open.tag.qualified();
    // `InterfaceCompiler.getInnerClassName`: a user `className` must be a
    // valid AS identifier, unique in the document; violations fall back
    // to a generated name but still report.
    if let Some(attr) = open.attrs.iter().find(|a| a.name == "className") {
        if !super::super::checks::is_valid_as_identifier(&attr.value) {
            return Err(ParseError::ClassNameInvalid {
                line: open.tag.line,
            });
        }
        if !cursor.inner_class_names.insert(attr.value.clone()) {
            return Err(ParseError::ClassNameSpecifiedMoreThanOnce {
                line: open.tag.line,
            });
        }
    }
    let attrs = open.attrs;
    let fallback = (open.tag.line, open.tag.col);
    let mut first_child: Option<String> = None;
    let mut children = Vec::new();
    loop {
        match cursor.peek() {
            None => return Err(ParseError::UnexpectedEnd),
            Some(Tok::Close { .. }) => break,
            Some(Tok::Text(_)) => {
                if let Some(Tok::Text(t)) = cursor.toks.get(cursor.pos).cloned() {
                    cursor.pos += 1;
                    if !t.trim().is_empty() {
                        children.push(Node::Text(t));
                    }
                }
            }
            Some(Tok::Open { .. }) => {
                if let Some(node) = cursor.next_child(|c, o| parse_ui_child(c, o, &qual))? {
                    // The grammar admits exactly one element child; a
                    // second one is the reference's
                    // `'<'x'>' is not allowed to follow '</'y'>'` error.
                    let (qualified, line, col) =
                        super::super::checks::child_element(&node, fallback);
                    if let Some(first) = &first_child {
                        return Err(ParseError::InlineSecondRoot {
                            line,
                            col,
                            qualified,
                            first: first.clone(),
                        });
                    }
                    first_child = Some(qualified);
                    children.push(node);
                }
            }
        }
    }
    cursor.expect_close(&qual)?;
    Ok(Node::InlineComponent {
        attributes: attrs,
        children,
    })
}

/// Shared `RemoteObject` / `WebService` / `Operation` / `method` /
/// `arguments` container shape: request nodes, nested service nodes, and
/// UI children.
pub(super) fn parse_service(
    cursor: &mut Cursor,
    open: Open,
    kind: ServiceKind,
) -> Result<Node, ParseError> {
    let qual = open.tag.qualified();
    let line = open.tag.line;
    let attrs = open.attrs;
    let mut children = Vec::new();
    loop {
        match cursor.peek() {
            None => return Err(ParseError::UnexpectedEnd),
            Some(Tok::Close { .. }) => break,
            Some(Tok::Text(_)) => {
                return Err(ParseError::UnexpectedText {
                    context: "parseService",
                });
            }
            Some(Tok::Open { .. }) => {
                if let Some(node) = cursor.next_child(|c, o| {
                    let child_qual = o.tag.qualified();
                    match o.lang {
                        None => parse_ui_component(c, o),
                        Some(Lang::Request) => parse_request(c, &o),
                        Some(
                            Lang::Operation
                            | Lang::Method
                            | Lang::Arguments
                            | Lang::RemoteObject
                            | Lang::WebService,
                        ) => {
                            let nested = match o.lang {
                                Some(Lang::Operation) => ServiceKind::Operation,
                                Some(Lang::Method) => ServiceKind::Method,
                                Some(Lang::Arguments) => ServiceKind::Arguments,
                                Some(Lang::RemoteObject) => ServiceKind::RemoteObject,
                                _ => ServiceKind::WebService,
                            };
                            parse_service(c, o, nested)
                        }
                        Some(other) => Err(ParseError::UnsupportedLanguage {
                            element: child_qual,
                            production: other.production(),
                        }),
                    }
                })? {
                    children.push(node);
                }
            }
        }
    }
    cursor.expect_close(&qual)?;
    match kind {
        ServiceKind::RemoteObject => Ok(Node::RemoteObject {
            attributes: attrs,
            children,
            line,
        }),
        ServiceKind::WebService => Ok(Node::WebService {
            attributes: attrs,
            children,
            line,
        }),
        ServiceKind::Operation => Ok(Node::Operation {
            attributes: attrs,
            children,
        }),
        ServiceKind::Method => Ok(Node::Method {
            attributes: attrs,
            children,
        }),
        ServiceKind::Arguments => Ok(Node::Arguments {
            attributes: attrs,
            children,
        }),
    }
}

/// `parseHTTPService`: `request` / UI children.
pub(super) fn parse_http_service(cursor: &mut Cursor, open: Open) -> Result<Node, ParseError> {
    let qual = open.tag.qualified();
    let line = open.tag.line;
    let attrs = open.attrs;
    let mut children = Vec::new();
    loop {
        match cursor.peek() {
            None => return Err(ParseError::UnexpectedEnd),
            Some(Tok::Close { .. }) => break,
            Some(Tok::Text(_)) => {
                return Err(ParseError::UnexpectedText {
                    context: "parseHTTPService",
                });
            }
            Some(Tok::Open { .. }) => {
                if let Some(node) = cursor.next_child(|c, o| {
                    let child_qual = o.tag.qualified();
                    match o.lang {
                        None => parse_ui_component(c, o),
                        Some(Lang::Request) => parse_request(c, &o),
                        Some(other) => Err(ParseError::UnsupportedLanguage {
                            element: child_qual,
                            production: other.production(),
                        }),
                    }
                })? {
                    children.push(node);
                }
            }
        }
    }
    cursor.expect_close(&qual)?;
    Ok(Node::HttpService {
        attributes: attrs,
        children,
        line,
    })
}

/// `parseRequest`: character data or anonymous-object children.
pub(super) fn parse_request(cursor: &mut Cursor, open: &Open) -> Result<Node, ParseError> {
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
                if let Some(node) = cursor.next_child(parse_anonymous_object)? {
                    children.push(node);
                }
            }
        }
    }
    cursor.expect_close(&qual)?;
    Ok(Node::Request { children })
}
