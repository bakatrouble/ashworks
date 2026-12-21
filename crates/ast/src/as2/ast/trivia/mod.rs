//! Node ids and lexer-gap trivia: the side table a printer reads
//! leading/trailing comments and blank lines from.
//!
//! The AS2 lexer skips whitespace/comments, so gaps between tokens
//! are reconstructed from token spans (every non-gap byte belongs
//! to a token): [`gaps_for`] splits each gap with [`split_gap`]
//! into owned segments. [`TriviaTable::collect`] then span-matches
//! gaps onto numbered nodes ([`super::number_nodes`]) and stores
//! the result keyed by both [`NodeId`] and [`Span`]. Hand-built
//! (unnumbered) trees simply miss every lookup — printers treat a
//! miss as "no trivia".

pub(crate) mod collect;

use crate::as2::ast::Document;
use crate::as2::span::Span;

pub use ash_ids::NodeId;

/// A lexer token as the gap/trivia builders see it: only its source
/// span matters. Implemented by the parser crate's token type
/// (`ash-as2`), keeping the token definitions with the lexer.
pub trait TokenSpan {
    /// The token's source span.
    fn token_span(&self) -> Span;
}
use std::collections::HashMap;

/// Node id of a node no numbering pass has reached (hand-built
/// trees; parsed documents are numbered from 1 by
/// [`super::number_nodes`]).
pub const UNNUMBERED_NODE: NodeId = NodeId::new(0);

/// Kind of one lexed-gap segment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TriviaKind {
    Whitespace,
    LineComment,
    BlockComment,
}

/// One maximal run of gap text (whitespace, a `//` comment incl.
/// its terminating newline, or a `/* … */` comment).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TriviaSegment {
    pub span: Span,
    pub kind: TriviaKind,
    pub text: String,
}

impl TriviaSegment {
    #[must_use]
    pub fn is_comment(&self) -> bool {
        self.kind != TriviaKind::Whitespace
    }

    /// Newlines in the segment text (`\n`, `\r\n`, lone `\r`).
    #[must_use]
    pub fn newline_count(&self) -> usize {
        let bytes = self.text.as_bytes();
        let mut count = 0;
        let mut i = 0;
        while i < bytes.len() {
            match bytes[i] {
                b'\n' => count += 1,
                b'\r' => {
                    count += 1;
                    if bytes.get(i + 1) == Some(&b'\n') {
                        i += 1;
                    }
                }
                _ => {}
            }
            i += 1;
        }
        count
    }
}

/// The gap before one token (or the trailing gap after the last
/// token): text the lexer skipped between the previous token's
/// end and this token's start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gap {
    pub span: Span,
    pub segments: Vec<TriviaSegment>,
}

impl Gap {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.segments.is_empty()
    }
}

/// Split gap `text` (starting at `span.start` in its file) into
/// whitespace / line-comment / block-comment segments. An
/// unterminated block comment runs to the end of the gap.
#[must_use]
pub fn split_gap(span: Span, text: &str) -> Vec<TriviaSegment> {
    let mut segments = vec![];
    let mut rest = text;
    let mut offset = span.start;
    let seg = |kind: TriviaKind, start: usize, body: &str| TriviaSegment {
        span: Span {
            start,
            end: start + body.len(),
            file: span.file,
        },
        kind,
        text: body.to_owned(),
    };
    while !rest.is_empty() {
        if let Some(body) = rest.strip_prefix("//") {
            let line_end = body.find(['\n', '\r']).map_or(body.len(), |i| {
                i + if body[i..].starts_with("\r\n") { 2 } else { 1 }
            });
            let whole = &rest[..2 + line_end];
            segments.push(seg(TriviaKind::LineComment, offset, whole));
            offset += whole.len();
            rest = &rest[whole.len()..];
        } else if rest.starts_with("/*") {
            let whole_len = rest.find("*/").map_or(rest.len(), |i| i + 2);
            let whole = &rest[..whole_len];
            segments.push(seg(TriviaKind::BlockComment, offset, whole));
            offset += whole.len();
            rest = &rest[whole.len()..];
        } else {
            let ws_len = rest
                .find(|c: char| !(c == ' ' || c == '\t' || c == '\r' || c == '\n'))
                .unwrap_or(rest.len());
            let whole_len = if ws_len == 0 {
                rest.chars().next().map_or(0, char::len_utf8)
            } else {
                ws_len
            };
            let whole = &rest[..whole_len];
            segments.push(seg(TriviaKind::Whitespace, offset, whole));
            offset += whole.len();
            rest = &rest[whole.len()..];
        }
    }
    segments
}

/// Gaps for a token stream lexed from `source` (BOM-stripped, as
/// token spans are): `result[i]` is the gap before `tokens[i]`,
/// and the final entry is the trailing gap after the last token.
#[must_use]
pub fn gaps_for<T: TokenSpan>(source: &str, tokens: &[T]) -> Vec<Gap> {
    let mut gaps = Vec::with_capacity(tokens.len() + 1);
    let mut prev_end = 0;
    for token in tokens {
        let span = token.token_span();
        let (start, end) = (span.start, span.end);
        let text = source.get(prev_end..start).unwrap_or("");
        gaps.push(Gap {
            span: Span {
                start: prev_end,
                end: start,
                file: span.file,
            },
            segments: split_gap(
                Span {
                    start: prev_end,
                    end: start,
                    file: span.file,
                },
                text,
            ),
        });
        prev_end = end;
    }
    let file = tokens
        .last()
        .map_or(Span::default().file, |t| t.token_span().file);
    let text = source.get(prev_end..).unwrap_or("");
    gaps.push(Gap {
        span: Span {
            start: prev_end,
            end: source.len(),
            file,
        },
        segments: split_gap(
            Span {
                start: prev_end,
                end: source.len(),
                file,
            },
            text,
        ),
    });
    gaps
}

/// Leading/trailing trivia attached to one node.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Trivia {
    pub leading: Vec<TriviaSegment>,
    pub trailing: Vec<TriviaSegment>,
}

/// Node-id-keyed (and span-keyed) trivia side table.
#[derive(Debug, Clone, Default)]
pub struct TriviaTable {
    by_node: HashMap<NodeId, Trivia>,
    by_span: HashMap<Span, Trivia>,
}

impl TriviaTable {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&mut self, id: NodeId, trivia: Trivia) {
        self.by_node.insert(id, trivia);
    }

    #[must_use]
    pub fn get(&self, id: NodeId) -> Option<&Trivia> {
        self.by_node.get(&id)
    }

    pub fn insert_span(&mut self, span: Span, trivia: Trivia) {
        self.by_span.insert(span, trivia);
    }

    #[must_use]
    pub fn for_span(&self, span: Span) -> Option<&Trivia> {
        self.by_span.get(&span)
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.by_node.is_empty() && self.by_span.is_empty()
    }

    /// Build the table for a numbered `document` from lexer
    /// `gaps` ([`gaps_for`]) over `tokens`. Each node's leading
    /// trivia is the gap before the first token starting at or
    /// after the node's span start; trailing trivia is the gap
    /// before the first token starting at or after the node's
    /// span end. Several nodes sharing a span start share the
    /// same leading gap (a printer emits it once, at the
    /// outermost such node).
    #[must_use]
    pub fn collect<T: TokenSpan>(document: &Document, gaps: &[Gap], tokens: &[T]) -> Self {
        let mut table = Self::new();
        let mut nodes: Vec<(NodeId, Span)> = vec![];
        collect::collect_document(document, &mut nodes);
        for (id, span) in nodes {
            let lead = tokens.partition_point(|t| t.token_span().start < span.start);
            let trail = tokens.partition_point(|t| t.token_span().start < span.end);
            let trivia = Trivia {
                leading: gaps.get(lead).map_or_else(Vec::new, |g| g.segments.clone()),
                trailing: gaps
                    .get(trail)
                    .map_or_else(Vec::new, |g| g.segments.clone()),
            };
            table.by_span.insert(span, trivia.clone());
            if id != UNNUMBERED_NODE {
                table.by_node.insert(id, trivia);
            }
        }
        table
    }
}
