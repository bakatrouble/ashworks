//! Token cursor: peek/pop, child parsing with recovery, and the
//! close-tag expectation (`expect_close`).

use super::{Cursor, Open, ParseError, Tok};

impl Cursor {
    pub(crate) fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.pos)
    }

    pub(crate) fn next_open(&mut self) -> Option<Open> {
        match self.toks.get(self.pos) {
            Some(Tok::Open { tag, lang, attrs }) => {
                let open = Open {
                    tag: tag.clone(),
                    lang: *lang,
                    attrs: attrs.clone(),
                };
                self.pos += 1;
                Some(open)
            }
            _ => None,
        }
    }

    /// Parse one child element opening at the cursor. In recovery mode a
    /// failing child is recorded, its whole subtree is skipped, and
    /// parsing continues with the next sibling (`Ok(None)`); otherwise
    /// the child (or the error) propagates. The skip restarts from the
    /// child's opening tag so partially-consumed nests cannot desync the
    /// parent loop. Always terminates: the skip consumes at least the
    /// opening tag unless already at EOF (which ends the parent loop).
    pub(crate) fn next_child<T>(
        &mut self,
        parse: impl FnOnce(&mut Cursor, Open) -> Result<T, ParseError>,
    ) -> Result<Option<T>, ParseError> {
        let start = self.pos;
        let Some(open) = self.next_open() else {
            return Err(ParseError::UnexpectedEnd);
        };
        match parse(self, open) {
            Ok(node) => Ok(Some(node)),
            // Structural failures abort recovery: the reference grammar
            // throws on mismatched closes and leaf-text child elements
            // instead of resynchronizing (their subtrees swallow
            // ancestor closes, cascading spurious EOF errors).
            Err(
                error @ (ParseError::UnexpectedElementAt { .. } | ParseError::MismatchedEnd { .. }),
            ) => Err(error),
            Err(ParseError::UnexpectedEnd) if self.recover => {
                // EOF inside the child: the token stream is exhausted,
                // so the parent loop re-raises the same fatal
                // (`UnexpectedEnd` maps to the single Xerces structures
                // fatal at EOF, `MxmlScanner.java:201-219`). Recording
                // it here too would report that fatal twice.
                self.pos = start;
                skip_subtree(self);
                Ok(None)
            }
            Err(error) if self.recover => {
                self.errors.push(error);
                self.pos = start;
                skip_subtree(self);
                Ok(None)
            }
            Err(error) => Err(error),
        }
    }

    pub(crate) fn expect_close(&mut self, open_qual: &str) -> Result<(), ParseError> {
        match self.toks.get(self.pos) {
            Some(Tok::Close { qualified, .. }) if qualified == open_qual => {
                self.pos += 1;
                Ok(())
            }
            Some(Tok::Close {
                qualified,
                line,
                col,
            }) => Err(ParseError::MismatchedEnd {
                expected: open_qual.to_string(),
                found: qualified.clone(),
                line: *line,
                col: col.saturating_add(2),
            }),
            Some(Tok::Open { tag, .. }) => Err(ParseError::MismatchedEnd {
                expected: open_qual.to_string(),
                found: "(element not closed)".to_string(),
                line: tag.line,
                col: tag.col,
            }),
            Some(_) => Err(ParseError::MismatchedEnd {
                expected: open_qual.to_string(),
                found: "(element not closed)".to_string(),
                line: 0,
                col: 0,
            }),
            None => Err(ParseError::UnexpectedEnd),
        }
    }
}

/// Skip one whole element subtree starting at an opening tag (balanced
/// open/close counting, text ignored). Stops at EOF.
fn skip_subtree(cursor: &mut Cursor) {
    let mut depth = 0usize;
    while let Some(tok) = cursor.toks.get(cursor.pos) {
        match tok {
            Tok::Open { .. } => {
                depth += 1;
                cursor.pos += 1;
            }
            Tok::Close { .. } => {
                cursor.pos += 1;
                if depth <= 1 {
                    break;
                }
                depth -= 1;
            }
            Tok::Text(..) => {
                cursor.pos += 1;
            }
        }
    }
}
