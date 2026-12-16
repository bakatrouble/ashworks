//! E4X XML-literal conversion and snippet recovery, split from `primary`
//! for the 400-line layout cap.
//!
//! The reference parses XML literals token-by-token through the shared
//! scanner (`Parser.java:1180-1493`). Each `{…}` in element content is a
//! full `parseExpressionList` (`Parser.java:1459-1467`); when it stops on an
//! unexpected token, `match(RIGHTBRACE)`'s `skiperror(RIGHTBRACE_TOKEN)`
//! (`Parser.java:357-394`) consumes to the *first* `}` from there and the
//! content loop resumes at the following text. A nested `{` in that text
//! opens another snippet. This module reproduces that chain with a
//! recovering sub-parser per `{`, translating diagnostics back to absolute
//! `positionOfMark()` coordinates (`Parser.java:287-290`,
//! `InputBuffer.java:459-470`).

use super::{PResult, ParseError, Parser};
use crate::ast::{Expr, ExprKind, XmlPart};
use crate::diag::AscCode;
use crate::lexer::token::sat_u32;
use crate::lexer::tokenize_all;
use crate::lexer::{Span, TokenKind, XmlMark, XmlSeg};

impl Parser {
    /// Convert a lexed `Xml` token into `ExprKind::Xml`, with `{…}` sources
    /// parsed as full expressions and their diagnostics reported at
    /// reference positions. An unterminated element reports
    /// `kError_Lexical_NoMatchingTag` at `positionOfMark` (`Parser.java:1242`).
    pub(crate) fn finish_xml_literal(
        &mut self,
        ts: Span,
        segs: Vec<XmlSeg>,
        is_list: bool,
        no_match: Option<XmlMark>,
    ) -> PResult<Expr> {
        let mut parts = Vec::with_capacity(segs.len());
        let mut collected: Vec<ParseError> = Vec::new();
        let mut fatal: Option<ParseError> = None;
        let mut last_snippet_mark: Option<SnippetMark> = None;
        for seg in segs {
            match seg {
                // `Raw` (comments/CDATA/PIs) is kept verbatim: entities in
                // CDATA must not decode.
                XmlSeg::Text(t) | XmlSeg::Raw(t) => parts.push(XmlPart::Text(t)),
                XmlSeg::Code {
                    text,
                    line,
                    column,
                    offset,
                } => {
                    let (exprs, code_errors, mark) =
                        Self::parse_snippet_chain(&text, line, column, offset, &mut fatal);
                    collected.extend(code_errors);
                    if let Some(m) = mark {
                        last_snippet_mark = Some(m);
                    }
                    for mut e in exprs {
                        e.span = ts;
                        parts.push(XmlPart::Expr(Box::new(e)));
                    }
                }
            }
        }
        if let Some(m) = no_match {
            // `xmltext_state` never marks after this point
            // (`Scanner.java:1276-1312`), so the last snippet's `}` (where
            // the reference's `match(RIGHTBRACE)` stopped) is the anchor.
            let (offset, line, column) = last_snippet_mark.unwrap_or((m.offset, m.line, m.column));
            self.sticky_mark = Some(Span {
                offset,
                len: 0,
                line,
                column,
            });
            collected.push(ParseError {
                offset,
                line,
                column,
                message: "Syntax error: XML does not have matching begin and end tags.".to_string(),
                code: AscCode::Uncoded,
            });
        }
        let xml = self.spanned(ts, ExprKind::Xml { parts, is_list });
        if self.recover {
            self.errors.extend(collected);
            Ok(xml)
        } else if let Some(error) = fatal.or_else(|| collected.into_iter().next()) {
            Err(error)
        } else {
            Ok(xml)
        }
    }

    /// Parse one `{…}` source and every snippet left behind by
    /// `skiperror(RIGHTBRACE)` inside it. Each snippet's closing `}` (the
    /// first one from the expression's stopping point) is where the XML
    /// content loop resumes, so the next `{` in the remaining text opens a
    /// new snippet. Returns the collected diagnostics and the absolute
    /// position of the last `}` the reference would have marked.
    fn parse_snippet_chain(
        text: &str,
        line: u32,
        column: u32,
        offset: usize,
        fatal: &mut Option<ParseError>,
    ) -> (Vec<Expr>, Vec<ParseError>, Option<SnippetMark>) {
        let mut exprs = Vec::new();
        let mut errors = Vec::new();
        let mut mark = None;
        let mut from = 0usize;
        let mut guard = 0usize;
        while from < text.len() {
            guard += 1;
            if guard > MAX_SNIPPETS {
                break;
            }
            let snippet = format!("{}}}", &text[from..]);
            let (toks, lex) = tokenize_all(&snippet);
            let (base_line, base_col) = Self::line_col_at(text, line, column, 0, from);
            let mut sub = Parser::new(toks);
            sub.recover = true;
            match sub.parse_expr() {
                Ok(e) => exprs.push(e),
                Err(e) => {
                    fatal.get_or_insert(Self::abs_error(&e, base_line, base_col, offset + from));
                    exprs.push(Expr::new(
                        ExprKind::Null,
                        Span {
                            offset: offset + from,
                            len: 0,
                            line,
                            column,
                        },
                    ));
                }
            }
            // Java `match(RIGHTBRACE_TOKEN)` at `Parser.java:1466`.
            let _ = sub.expect(&TokenKind::RBrace);
            for e in std::mem::take(&mut sub.errors) {
                errors.push(Self::abs_error(&e, base_line, base_col, offset + from));
            }
            for e in lex {
                errors.push(Self::abs_error(
                    &ParseError {
                        offset: e.offset,
                        line: e.line,
                        column: e.column,
                        message: e.message,
                        code: e.code,
                    },
                    base_line,
                    base_col,
                    offset + from,
                ));
            }
            let brace = sub
                .last_consumed()
                .filter(|t| matches!(t.kind, TokenKind::RBrace))
                .map_or(snippet.len().saturating_sub(1), |t| t.span.offset);
            let end = (from + brace).min(text.len());
            let (bl, bc) = Self::line_col_at(text, base_line, base_col, from, end);
            mark = Some((offset + end, bl, bc));
            // Resume content scanning after the `}`; the next `{` in the
            // remaining text opens another snippet (`Parser.java:1459`).
            let rest = text.get(end.saturating_add(1)..).unwrap_or("");
            match rest.find('{') {
                Some(next) => from = end + 1 + next + 1,
                None => break,
            }
        }
        (exprs, errors, mark)
    }

    /// Translate a snippet-relative diagnostic into absolute source
    /// coordinates using the `{…}` source's recorded start position.
    fn abs_error(e: &ParseError, line: u32, column: u32, offset: usize) -> ParseError {
        ParseError {
            offset: offset.saturating_add(e.offset),
            line: line.saturating_add(e.line.saturating_sub(1)),
            column: if e.line == 1 {
                column.saturating_add(e.column.saturating_sub(1))
            } else {
                e.column
            },
            message: e.message.clone(),
            code: e.code,
        }
    }

    /// `(line, column)` at `idx` in `text`, given that `text[from]` sits at
    /// `(line, column)`. Used to place a snippet that follows an error
    /// recovery boundary inside the same original `{…}` source.
    fn line_col_at(text: &str, line: u32, column: u32, from: usize, idx: usize) -> (u32, u32) {
        let lo = from.min(text.len());
        let hi = idx.max(lo).min(text.len());
        let prefix = &text[lo..hi];
        let newlines = sat_u32(prefix.bytes().filter(|&b| b == b'\n').count());
        if newlines == 0 {
            (line, column + sat_u32(prefix.chars().count()))
        } else {
            let last = prefix.rfind('\n').unwrap_or(0);
            (
                line + newlines,
                sat_u32(prefix[last + 1..].chars().count()) + 1,
            )
        }
    }
}

const MAX_SNIPPETS: usize = 512;

/// Absolute position of a snippet-closing `}`.
type SnippetMark = (usize, u32, u32);
