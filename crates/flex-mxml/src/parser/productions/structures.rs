//! Structural language elements (`parseLibrary`, `parseDefinition`,
//! `parsePrivate`, `parseDesignLayer`, `parseReparent`,
//! `parseInlineComponent`, shared service containers).
//!
//! Split from `services` so each file stays under the layout line cap.

use super::super::scan::Lang;
use super::super::{Cursor, Open, ParseError, Tok};
use super::services::{parse_arguments, parse_request};
use super::{invalid_token, parse_ui_child, parse_ui_component, peek_open, text_token};
use crate::dom::Node;

/// Which service wrapper is being parsed (all share the request/operation
/// child shape; only the DOM variant differs).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ServiceKind {
    RemoteObject,
    WebService,
    Operation,
    Method,
}

/// `parseLibrary` (`Grammar.jj:950-966`): Definition children only.
pub(super) fn parse_library(cursor: &mut Cursor, open: &Open) -> Result<Node, ParseError> {
    let qual = open.tag.qualified();
    let expected_lang = open.lang;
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
                let Some((child_qual, child_lang, child_line, child_col)) = peek_open(cursor)
                else {
                    return Err(ParseError::UnexpectedEnd);
                };
                if child_lang != Some(Lang::Definition) {
                    return Err(invalid_token(
                        prev,
                        format!("<{child_qual}>"),
                        child_line,
                        child_col,
                    ));
                }
                if let Some(node) = cursor.next_child(parse_definition)? {
                    children.push(node);
                }
                prev = format!("</{child_qual}>");
            }
        }
    }
    cursor.expect_close(&qual, expected_lang)?;
    Ok(Node::Library {
        children,
        line: open.tag.line,
    })
}

/// `parseDefinition` (`Grammar.jj:974-987`): optional single
/// design-layer/component child, no character data.
pub(super) fn parse_definition(cursor: &mut Cursor, open: Open) -> Result<Node, ParseError> {
    let qual = open.tag.qualified();
    let expected_lang = open.lang;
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
    let mut prev = format!("<{qual}>");
    let mut seen_child = false;
    loop {
        match cursor.peek() {
            None => return Err(ParseError::UnexpectedEnd),
            Some(Tok::Close { .. }) => break,
            Some(Tok::Text(..)) => {
                let (text, tline, tcol) = text_token(cursor).unwrap_or_default();
                return Err(invalid_token(prev, text, tline, tcol));
            }
            Some(Tok::Open { .. }) => {
                let Some((child_qual, child_lang, child_line, child_col)) = peek_open(cursor)
                else {
                    return Err(ParseError::UnexpectedEnd);
                };
                if seen_child || (child_lang.is_some() && child_lang != Some(Lang::DesignLayer)) {
                    return Err(invalid_token(
                        prev,
                        format!("<{child_qual}>"),
                        child_line,
                        child_col,
                    ));
                }
                let parent_prev = prev.clone();
                if let Some(node) = cursor.next_child(|c, o| {
                    if o.lang == Some(Lang::DesignLayer) {
                        parse_design_layer(c, o)
                    } else {
                        parse_ui_child(c, o, parent_prev, false, false)
                    }
                })? {
                    children.push(node);
                    seen_child = true;
                }
                prev = format!("</{child_qual}>");
            }
        }
    }
    cursor.expect_close(&qual, expected_lang)?;
    Ok(Node::Definition {
        attributes: attrs,
        children,
        line: open.tag.line,
    })
}

/// `parsePrivate` (`Grammar.jj:932-942`): `( <SKIP_ELEMENT> |
/// <CDATA> )*` between the Private tags. The scanner already dropped
/// every element token inside the subtree (`LEX_FLEX2_PRIVATE`,
/// `MxmlScanner.java:300-313`), so only character-data tokens can
/// appear here; the production discards them and the DOM keeps an
/// empty subtree (matching the scanner-side `PrivateNode`, whose
/// skipped children never become nodes). Attributes ride along for
/// the `SyntaxAnalyzer` extra-attribute check
/// (`SyntaxAnalyzer.java:403-405`).
pub(super) fn parse_private(cursor: &mut Cursor, open: Open) -> Result<Node, ParseError> {
    let qual = open.tag.qualified();
    let expected_lang = open.lang;
    let attrs = open.attrs;
    loop {
        match cursor.peek() {
            None => return Err(ParseError::UnexpectedEnd),
            Some(Tok::Close { .. }) => break,
            Some(Tok::Text(..)) => {
                cursor.pos += 1;
            }
            Some(Tok::Open { .. }) => {
                // Unreachable through `tokenize` (skipped opens never
                // become tokens); keep the grammar refusal for any
                // hand-built token stream.
                let Some((child_qual, _, child_line, child_col)) = peek_open(cursor) else {
                    return Err(ParseError::UnexpectedEnd);
                };
                return Err(invalid_token(
                    format!("<{qual}>"),
                    format!("<{child_qual}>"),
                    child_line,
                    child_col,
                ));
            }
        }
    }
    cursor.expect_close(&qual, expected_lang)?;
    Ok(Node::Private {
        attributes: attrs,
        children: Vec::new(),
        line: open.tag.line,
    })
}

/// `parseDesignLayer`: layer attributes plus UI children.
pub(super) fn parse_design_layer(cursor: &mut Cursor, open: Open) -> Result<Node, ParseError> {
    let qual = open.tag.qualified();
    let expected_lang = open.lang;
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
                    prev.clone_from(&t);
                    children.push(Node::Text(t));
                }
            }
            Some(Tok::Open { .. }) => {
                let child_qual = peek_open(cursor).map_or_else(String::new, |(q, ..)| q);
                if let Some(node) =
                    cursor.next_child(|c, o| parse_ui_child(c, o, prev.clone(), false, false))?
                {
                    children.push(node);
                }
                prev = format!("</{child_qual}>");
            }
        }
    }
    cursor.expect_close(&qual, expected_lang)?;
    Ok(Node::DesignLayer {
        attributes: attrs,
        children,
        line: open.tag.line,
    })
}

/// `parseReparent`: always empty (attributes carry target/states).
pub(super) fn parse_reparent(cursor: &mut Cursor, open: Open) -> Result<Node, ParseError> {
    let qual = open.tag.qualified();
    let expected_lang = open.lang;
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
    cursor.expect_close(&qual, expected_lang)?;
    Ok(Node::Reparent {
        attributes: attrs,
        children: Vec::new(),
        line: open.tag.line,
    })
}

/// `parseInlineComponent` (`Grammar.jj:896-909`): exactly one
/// design-layer/component child, no character data.
pub(super) fn parse_inline_component(cursor: &mut Cursor, open: Open) -> Result<Node, ParseError> {
    let qual = open.tag.qualified();
    let expected_lang = open.lang;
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
                let Some((child_qual, child_lang, child_line, child_col)) = peek_open(cursor)
                else {
                    return Err(ParseError::UnexpectedEnd);
                };
                if first_child.is_none()
                    && child_lang.is_some()
                    && child_lang != Some(Lang::DesignLayer)
                {
                    return Err(invalid_token(
                        prev,
                        format!("<{child_qual}>"),
                        child_line,
                        child_col,
                    ));
                }
                let parent_prev = prev.clone();
                if let Some(node) = cursor.next_child(|c, o| {
                    if o.lang == Some(Lang::DesignLayer) {
                        parse_design_layer(c, o)
                    } else {
                        parse_ui_child(c, o, parent_prev, false, false)
                    }
                })? {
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
                prev = format!("</{child_qual}>");
            }
        }
    }
    cursor.expect_close(&qual, expected_lang)?;
    Ok(Node::InlineComponent {
        attributes: attrs,
        children,
        line: open.tag.line,
    })
}

/// Shared `RemoteObject` / `WebService` / `Operation` / `method`
/// container shape, each admitting only its Grammar.jj child kind
/// (`parseRemoteObject`/`parseWebService`/`parseOperation`/
/// `parseMethod`, `Grammar.jj:711-831`) plus UI components.
pub(super) fn parse_service(
    cursor: &mut Cursor,
    open: Open,
    kind: ServiceKind,
) -> Result<Node, ParseError> {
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
                if let Some(node) = cursor.next_child(|c, o| {
                    let invalid = invalid_token(
                        parent_prev,
                        format!("<{}>", o.tag.qualified()),
                        o.tag.line,
                        o.tag.col,
                    );
                    match (kind, o.lang) {
                        (_, None) => parse_ui_component(c, o),
                        (ServiceKind::RemoteObject, Some(Lang::Method)) => {
                            parse_service(c, o, ServiceKind::Method)
                        }
                        (ServiceKind::WebService, Some(Lang::Operation)) => {
                            parse_service(c, o, ServiceKind::Operation)
                        }
                        (ServiceKind::Operation, Some(Lang::Request)) => parse_request(c, o),
                        (ServiceKind::Method, Some(Lang::Arguments)) => parse_arguments(c, o),
                        _ => Err(invalid),
                    }
                })? {
                    children.push(node);
                }
                prev = format!("</{child_qual}>");
            }
        }
    }
    cursor.expect_close(&qual, expected_lang)?;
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
            line,
        }),
        ServiceKind::Method => Ok(Node::Method {
            attributes: attrs,
            children,
            line,
        }),
    }
}
