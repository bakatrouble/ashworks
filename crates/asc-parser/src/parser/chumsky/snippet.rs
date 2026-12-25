//! E4X XML-literal conversion for the Chumsky grammar: `{…}` snippet
//! expressions are parsed with the Chumsky expression grammar (nested
//! run on the same worker thread — ECMA-357 `parseXMLLiteral` snippet
//! rule `Parser.java:1459-1467`), mirroring the handwritten chain's
//! recovery: `match(RIGHTBRACE)` + `skiperror(RIGHTBRACE_TOKEN)`
//! (`Parser.java:357-394`) consumes to the first `}` from where the
//! expression stopped, the content loop resumes at the following text,
//! and a nested `{` opens another snippet. Snippet diagnostics are
//! translated back to absolute `positionOfMark()` coordinates
//! (`Parser.java:287-290`, `InputBuffer.java:459-470`).

use super::driver::{GRAMMARS, setup};
use super::tokens::{Ctx, SpikeExtra, cursor_index};
use crate::ast::{Expr, ExprKind};
use crate::diag::AscCode;
use crate::lexer::token::sat_u32;
use crate::lexer::{Span, TokenKind, XmlCode, XmlMark};
use crate::parser::ParseError;
use ash_ast::xml::XmlDoc;
use chumsky::Parser as _;
use chumsky::prelude::*;
use std::cell::Cell;
use std::rc::Rc;

const MAX_SNIPPETS: usize = 512;

/// Absolute position of a snippet-closing `}`.
type SnippetMark = (usize, u32, u32);

/// Parse one snippet expression with the cached Chumsky expression
/// grammar on the current (worker) thread, reporting where the
/// expression stopped (token index) alongside the snippet-relative
/// parser diagnostics (generation order, lex diagnostics separate) —
/// the handwritten sub-parser's `parse_expr` + peek position.
pub(crate) fn parse_expr_snippet(
    src: &str,
) -> (Option<Expr>, Vec<ParseError>, Vec<ParseError>, Ctx, usize) {
    let (ctx, lex) = setup(src);
    let feeding: &[crate::lexer::Token] =
        if matches!(ctx.last().map(|t| &t.kind), Some(TokenKind::Eof)) {
            &ctx[..ctx.len() - 1]
        } else {
            &ctx[..]
        };
    let base = GRAMMARS.with(|grammars| grammars.get().expr.clone());
    let consumed = Rc::new(Cell::new(usize::MAX));
    let rec = Rc::clone(&consumed);
    let recorder = custom::<_, &[crate::lexer::Token], (), SpikeExtra>(move |inp| {
        rec.set(cursor_index(inp));
        Ok(())
    });
    // `parse_with_state` appends an end-of-input check, but a snippet
    // expression stops mid-stream (at the closing `}`): record the
    // stop index first, then swallow the tail so the check passes.
    let tail = super::tokens::any_tok()
        .repeated()
        .collect::<Vec<super::tokens::Tok<'_>>>();
    let parser = base.then_ignore(recorder).then_ignore(tail).boxed();
    let mut state = super::tokens::SpikeState {
        ctx: Some(ctx.clone()),
        ..super::tokens::SpikeState::default()
    };
    let result = parser.parse_with_state(feeding, &mut state);
    let (output, raw_errors) = result.into_output_errors();
    let mut errors: Vec<ParseError> = raw_errors.iter().map(|e| e.to_parse_error(&ctx)).collect();
    let mut config_errors = Vec::new();
    while let Some(error) = state.config_errors.pop() {
        config_errors.push(error.to_parse_error(&ctx));
    }
    config_errors.reverse();
    errors.extend(config_errors);
    let mut consumed_idx = consumed.get();
    if consumed_idx == usize::MAX {
        consumed_idx = raw_errors.first().map_or(0, |e| e.start);
    }
    consumed_idx = consumed_idx.min(ctx.len() - 1);
    drop(parser);
    (output, errors, lex, ctx, consumed_idx)
}

/// Convert a lexed `Xml` token payload to `ExprKind::Xml`, with `{…}`
/// sources parsed as full expressions and their diagnostics reported
/// at reference positions. An unterminated element reports
/// `kError_Lexical_NoMatchingTag` at `positionOfMark` (`Parser.java:1242`).
pub(crate) fn xml_kind(
    doc: XmlDoc<XmlCode>,
    is_list: bool,
    no_match: Option<XmlMark>,
    ts: Span,
) -> Result<ExprKind, Vec<ParseError>> {
    let mut collected: Vec<ParseError> = Vec::new();
    let mut fatal: Option<ParseError> = None;
    let mut last_snippet_mark: Option<SnippetMark> = None;
    // Map each scanned `{…}` source to an expression in document
    // order (the snippet chain may recover several expressions from
    // one source; they fold into one comma `Paren` hole).
    let mut convert = |code: XmlCode| -> Box<Expr> {
        let (mut exprs, code_errors, mark) =
            parse_snippet_chain(&code.text, code.line, code.column, code.offset, &mut fatal);
        collected.extend(code_errors);
        if let Some(m) = mark {
            last_snippet_mark = Some(m);
        }
        for e in &mut exprs {
            e.span = ts;
        }
        match exprs.len() {
            0 => Box::new(Expr::new(
                ExprKind::Null,
                Span {
                    offset: code.offset,
                    len: 0,
                    line: code.line,
                    column: code.column,
                },
            )),
            1 => Box::new(exprs.remove(0)),
            _ => Box::new(Expr::new(ExprKind::Paren(exprs), ts)),
        }
    };
    let root = doc.map(&mut convert);
    if let Some(m) = no_match {
        // `xmltext_state` never marks after this point
        // (`Scanner.java:1276-1312`), so the last snippet's `}` (where
        // the reference's `match(RIGHTBRACE)` stopped) is the anchor.
        let (offset, line, column) = last_snippet_mark.unwrap_or((m.offset, m.line, m.column));
        collected.push(ParseError {
            offset,
            line,
            column,
            message: "Syntax error: XML does not have matching begin and end tags.".to_string(),
            code: AscCode::Uncoded,
            found: None,
        });
    }
    let xml = ExprKind::Xml { root, is_list };
    if fatal.is_some() || !collected.is_empty() {
        // Fail-fast first diagnostic is the fatal snippet error when
        // present (mirrors `finish_xml_literal`); recovery surfaces
        // every collected diagnostic after it.
        let mut errs = Vec::new();
        if let Some(error) = fatal {
            // The fatal diagnostic is also present in `collected`
            // (it is the first parser error of its snippet); emit it
            // once, in fatal position.
            if let Some(pos) = collected.iter().position(|e| *e == error) {
                collected.remove(pos);
            }
            errs.push(error);
        }
        errs.extend(collected);
        Err(errs)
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
        let (output, parser_errors, lex_errors, ctx, consumed) = parse_expr_snippet(&snippet);
        let (base_line, base_col) = line_col_at(text, line, column, 0, from);
        let abs_offset = offset + from;
        if let Some(e) = output {
            exprs.push(e);
        } else {
            let first = parser_errors
                .first()
                .cloned()
                .unwrap_or_else(|| ParseError {
                    offset: 0,
                    line: 1,
                    column: 1,
                    message: "Syntax error: expecting identifier before end of program."
                        .to_string(),
                    code: AscCode::Uncoded,
                    found: None,
                });
            fatal.get_or_insert(abs_error(&first, base_line, base_col, abs_offset));
            exprs.push(Expr::new(
                ExprKind::Null,
                Span {
                    offset: abs_offset,
                    len: 0,
                    line,
                    column,
                },
            ));
        }
        // Java `match(RIGHTBRACE_TOKEN)` at `Parser.java:1466`, then
        // `skiperror(RIGHTBRACE_TOKEN)` to the first `}`.
        let (expect_error, brace) = expect_rbrace(&ctx, consumed, snippet.len());
        let mut sub_errors: Vec<ParseError> = parser_errors
            .iter()
            .map(|e| abs_error(e, base_line, base_col, abs_offset))
            .collect();
        if let Some(e) = expect_error {
            sub_errors.push(abs_error(&e, base_line, base_col, abs_offset));
        }
        errors.extend(sub_errors);
        for e in &lex_errors {
            errors.push(abs_error(e, base_line, base_col, abs_offset));
        }
        let end = (from + brace).min(text.len());
        let (bl, bc) = line_col_at(text, base_line, base_col, from, end);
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

/// `match(RIGHTBRACE)` + `skiperror(RIGHTBRACE)` over the snippet token
/// slice starting at `at`: if the next token is `}` it is consumed;
/// otherwise the expecting-rightbrace diagnostic is produced and
/// tokens are skipped to the first `}` (consumed) or Eof. Returns the
/// diagnostic (snippet-relative) and the `}` offset within the snippet
/// source (the appended `}` position when none was found).
fn expect_rbrace(ctx: &Ctx, at: usize, snippet_len: usize) -> (Option<ParseError>, usize) {
    let fallback = snippet_len.saturating_sub(1);
    let start = at.min(ctx.len() - 1);
    let tok = &ctx[start];
    if matches!(tok.kind, TokenKind::RBrace) {
        return (None, tok.span.offset);
    }
    let error = ParseError {
        offset: tok.span.offset,
        line: tok.span.line,
        column: tok.span.column,
        message: format!(
            "Syntax error: expecting rightbrace before {}.",
            tok.kind.reference_found(ctx.source())
        ),
        code: AscCode::Uncoded,
        found: None,
    };
    for tok in &ctx[start..] {
        match tok.kind {
            TokenKind::RBrace => return (Some(error), tok.span.offset),
            TokenKind::Eof => break,
            _ => {}
        }
    }
    (Some(error), fallback)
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
        found: e.found,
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
