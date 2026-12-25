//! `<` probing for E4X XML literals, split from `cursor.rs` for the
//! 400-line layout cap. The scanner state lives on `Cursor`; this module
//! only owns the XML-literal lookahead branch.

use super::cursor::Cursor;
use super::regex::PrevClass;
use super::token::{
    LexError, Token, TokenKind, lex_error, push_token, sat_u32, unexpected_char_error,
};
use super::xml::{XmlProbe, XmlScanError, scan_xml};

impl Cursor<'_> {
    /// Probes `<` for an XML literal; true when consumed.
    pub(crate) fn scan_lt(&mut self) -> Result<bool, LexError> {
        let (start, start_line, start_col) = (self.i, self.line, self.col);
        let c = self.bytes[self.i] as char;
        // `<` in primary position opens an XML literal (parser dispatches
        // `LESSTHAN_TOKEN` to `parseXMLLiteral`); lexing here keeps `/` in
        // markup from lexing as division. After a primary `<` is relational;
        // `.<`/`new <` never open; failed scans fall back to plain `<`.
        let type_arrow = matches!(
            self.out.last().map(|t: &Token| &t.kind),
            Some(TokenKind::Dot | TokenKind::KwNew)
        );
        if c == '<'
            && !type_arrow
            && self.src.get(start..start + 9) == Some("<![CDATA[")
            && !self.src[start + 9..].contains("]]>")
        {
            // Recovery mirrors `xmlcdata_state` (`Scanner.java:1221-1240`):
            // the scanner consumes everything to EOF hunting `]]>`, then
            // errors (general kind) at the `<`. Consuming to EOF keeps the
            // parser's cascades at the wrapper closers instead of lexing
            // the CDATA body as code tokens.
            if self.recover {
                let slice = &self.src[start..];
                let newlines = sat_u32(slice.bytes().filter(|&b| b == b'\n').count());
                self.line += newlines;
                self.col = if let Some(nl) = slice.rfind('\n') {
                    sat_u32(slice.len() - nl)
                } else {
                    self.col + sat_u32(slice.len())
                };
                self.i = self.src.len();
            }
            return Err(unexpected_char_error(
                start,
                start_line,
                start_col,
                self.src[start..].chars().next(),
            ));
        }
        if c == '<' && !type_arrow && !matches!(self.prev, PrevClass::Div | PrevClass::Primary) {
            match scan_xml(self.src, start) {
                Ok(XmlProbe::Xml {
                    doc,
                    is_list,
                    end,
                    no_match,
                }) => {
                    let len = end - start;
                    self.i = end;
                    self.prev = PrevClass::Primary;
                    let tok = push_token(
                        TokenKind::Xml {
                            doc,
                            is_list,
                            no_match,
                        },
                        len,
                        start,
                        start_line,
                        start_col,
                        self.newline_before,
                    );
                    self.out.push(tok);
                    // Multiline XML literals: advance the line count so later
                    // tokens keep real positions (entity text is already decoded
                    // in `scan_xml`).
                    let slice = &self.src[start..end];
                    let newlines = sat_u32(slice.bytes().filter(|&b| b == b'\n').count());
                    if let Some(nl) = slice.rfind('\n') {
                        self.line += newlines;
                        self.col = sat_u32(len - nl);
                    } else {
                        self.col += sat_u32(len);
                    }
                    self.newline_before = false;
                    return Ok(true);
                }
                Ok(XmlProbe::NotXml) => {
                    // Fall through to `<` as an operator.
                }
                Err(error) => {
                    // An unterminated `<!--` swallows to end of input (mirrors
                    // Java `skiperror(XML)` after the lexical error): later
                    // closes are reported missing instead of lexing comment
                    // text as code.
                    if matches!(error, XmlScanError::Syntax { .. })
                        && self.src.get(start..start + 4) == Some("<!--")
                    {
                        let slice = &self.src[start..];
                        let newlines = sat_u32(slice.bytes().filter(|&b| b == b'\n').count());
                        self.line += newlines;
                        self.col = if let Some(nl) = slice.rfind('\n') {
                            sat_u32(slice.len() - nl)
                        } else {
                            self.col + sat_u32(slice.len())
                        };
                        self.i = self.src.len();
                    }
                    return Err(lex_error(start, start_line, start_col, &error.to_string()));
                }
            }
        }
        Ok(false)
    }
}
