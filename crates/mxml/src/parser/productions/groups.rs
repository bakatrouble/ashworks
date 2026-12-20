//! Grouping productions (`parseDeclarations`, `parseState`,
//! `parseArray`) split out of `mod.rs` for the layout line cap; the
//! `Grammar.jj` production mapping is unchanged.

use super::super::scan::Lang;
use super::super::{Cursor, Open, ParseError, Tok};
use super::services::parse_array_child;
use super::{invalid_token, parse_ui_child, peek_open, text_token};
use crate::dom::Node;

/// `parseDeclarations`: service / faceless / UI children.
pub(super) fn parse_declarations(cursor: &mut Cursor, open: &Open) -> Result<Node, ParseError> {
    let qual = open.tag.qualified();
    let expected_lang = open.lang;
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
                // language components (Script/Style/Metadata), no
                // nested `<fx:Declarations>` (the token is a grammar
                // `InvalidToken` there), and no `Definition` — those
                // live only under `parseLibrary` (`Grammar.jj:950-966`).
                if matches!(
                    child_lang,
                    Some(
                        Lang::Script
                            | Lang::Style
                            | Lang::Metadata
                            | Lang::Declarations
                            | Lang::Definition
                    )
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
                    cursor.next_child(|c, o| parse_ui_child(c, o, prev.clone(), true, false))?
                {
                    children.push(node);
                }
                prev = format!("</{child_qual}>");
            }
        }
    }
    cursor.expect_close(&qual, expected_lang)?;
    Ok(Node::Declarations {
        children,
        line: open.tag.line,
    })
}

/// `parseState`: design-layer / faceless / UI children (supported
/// subset).
pub(super) fn parse_state(cursor: &mut Cursor, open: Open) -> Result<Node, ParseError> {
    let qual = open.tag.qualified();
    let expected_lang = open.lang;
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
                    cursor.next_child(|c, o| parse_ui_child(c, o, prev.clone(), false, false))?
                {
                    children.push(node);
                }
                prev = format!("</{child_qual}>");
            }
        }
    }
    cursor.expect_close(&qual, expected_lang)?;
    Ok(Node::State {
        attributes: attrs,
        children,
        line,
    })
}

/// `parseArray`: CDATA / primitives / nested arrays / UI children.
pub(super) fn parse_array(cursor: &mut Cursor, open: Open) -> Result<Node, ParseError> {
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
    Ok(Node::Array {
        attributes: attrs,
        children,
        line,
    })
}
