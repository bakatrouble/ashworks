//! Plain-writer lowering of the token-stream formatter.
//! The emitter decides, per piece: new line or same line,
//! blank-line count (capped), indent string, and the
//! intra-line separator (`need_space`); this module writes
//! those decisions to a `String` through a pending-
//! whitespace writer. A piece is one verbatim fragment; a
//! break is a pending newline plus one raw `"\n"` per capped
//! blank line; a separator is one pending space. Pending
//! whitespace realizes only when a non-empty piece flushes
//! and trailing pending whitespace is dropped — the
//! observable behaviour of the retired token-stream sink,
//! reproduced byte-for-byte. `ash-doc-ir` groups are not
//! used: pieces are final fragments whose decisions are
//! fixed by the never-join/never-split rules, so a width-
//! driven group could only re-decide them wrongly. One
//! post-process is preserved: a `catch`/`finally`/`else`
//! starting a line right after `}` is pulled onto the brace
//! line (`} catch (...) {`), respecting strings/comments
//! ([`join_clause_lines`]).

use crate::format::FormatOptions;
use ash_asc_parser::lexer::{Token, TokenKind};
use ash_lint::error::FormatError;
use ash_lint::spacing::{PieceInfo, SpacingOptions, need_space};
use ash_lint::trivia::{Segment, newline_count, split_gap, token_text};

/// Lower the lexed token stream (with trivia gaps) to text
/// and render. Mirrors the legacy `Formatter` state machine
/// in `format.rs` decision for decision.
pub(crate) fn render_source(
    src: &str,
    toks: &[Token],
    opts: &FormatOptions,
    insert_offsets: &[usize],
    remove_offsets: &[usize],
) -> Result<String, FormatError> {
    let inserts: std::collections::HashSet<usize> = insert_offsets.iter().copied().collect();
    let removes: std::collections::HashSet<usize> = remove_offsets.iter().copied().collect();
    let mut lower = Lowerer::new(opts);
    let mut prev_end = 0usize;
    for tok in toks {
        if matches!(tok.kind, TokenKind::Eof) {
            break;
        }
        lower.gap(&src[prev_end..tok.span.offset])?;
        if removes.contains(&tok.span.offset) {
            // REMOVE mode: the semicolon piece is dropped
            // but the token still drives spacing for the
            // next piece (Royale emits "" for its text).
            lower.prev = Some(PieceInfo::token(&tok.kind, ";"));
        } else {
            let text = token_text(src, tok);
            lower.piece(PieceInfo::token(&tok.kind, text), text, &tok.kind);
            if inserts.contains(&tok.span.end()) {
                lower.piece(
                    PieceInfo::token(&TokenKind::Semi, ";"),
                    ";",
                    &TokenKind::Semi,
                );
            }
        }
        prev_end = tok.span.end();
    }
    lower.gap(&src[prev_end..])?;
    Ok(lower.finish(src))
}

/// Pending-whitespace writer: a requested line break or
/// space materializes only when the next non-empty piece
/// flushes. Indentation is baked into pieces by the caller,
/// so the writer's own indent level is always zero.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Line {
    /// Nothing flushed yet: a break request is ignored.
    Initial,
    /// One break is pending.
    Push,
    /// Last flush realized any pending break.
    None,
}

struct Writer {
    out: String,
    line: Line,
    spaces: usize,
}

impl Writer {
    fn new() -> Self {
        Self {
            out: String::new(),
            line: Line::Initial,
            spaces: 0,
        }
    }

    fn append(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        if self.line == Line::Push {
            self.out.push('\n');
        }
        self.line = Line::None;
        if self.spaces > 0 {
            self.out.push_str(&" ".repeat(self.spaces));
            self.spaces = 0;
        }
        self.out.push_str(text);
    }

    fn push(&mut self) {
        if self.line == Line::Initial {
            return;
        }
        self.line = Line::Push;
        self.spaces = 0;
    }

    fn space(&mut self) {
        self.spaces += 1;
    }
}

struct Lowerer<'a> {
    opts: &'a FormatOptions,
    writer: Writer,
    depth: i32,
    pending_newlines: usize,
    after_line_comment: bool,
    prev: Option<PieceInfo<'a>>,
    emitted_any: bool,
    spacing: SpacingOptions,
    /// Per-paren "is a for-header" stack (for-semi gate).
    paren_for: Vec<bool>,
    for_pending: bool,
}

impl<'a> Lowerer<'a> {
    fn new(opts: &'a FormatOptions) -> Self {
        Self {
            opts,
            writer: Writer::new(),
            depth: 0,
            pending_newlines: 0,
            after_line_comment: false,
            prev: None,
            emitted_any: false,
            spacing: SpacingOptions {
                after_for_semicolon: opts.insert_space_after_for_semicolon,
                after_control_flow_keywords: opts.insert_space_after_control_flow_keywords,
                after_anonymous_function_keyword: opts
                    .insert_space_after_anonymous_function_keyword,
                after_comma: opts.insert_space_after_comma,
            },
            paren_for: Vec::new(),
            for_pending: false,
        }
    }

    fn effective_pending(&self) -> usize {
        if self.after_line_comment {
            self.pending_newlines.max(1)
        } else {
            self.pending_newlines
        }
    }

    fn indent(&self, level: i32) -> String {
        let level = usize::try_from(level).unwrap_or(0);
        if self.opts.use_spaces {
            " ".repeat(level * self.opts.tab_size.max(1))
        } else {
            "\t".repeat(level)
        }
    }

    fn gap(&mut self, gap: &str) -> Result<(), FormatError> {
        for segment in split_gap(gap)? {
            match segment {
                Segment::Whitespace(ws) => {
                    self.pending_newlines += newline_count(&ws);
                }
                Segment::LineComment(text) => {
                    let depth = self.depth;
                    self.emit(PieceInfo::comment(&text), &text, depth);
                    self.after_line_comment = true;
                }
                Segment::BlockComment(text) => {
                    let depth = self.depth;
                    self.emit(PieceInfo::comment(&text), &text, depth);
                }
                Segment::Other(text) => {
                    let depth = self.depth;
                    self.emit(PieceInfo::other(&text), &text, depth);
                }
            }
        }
        Ok(())
    }

    fn piece(&mut self, mut info: PieceInfo<'a>, text: &str, kind: &TokenKind) {
        let is_closer = matches!(
            kind,
            TokenKind::RBrace | TokenKind::RBracket | TokenKind::RParen
        );
        let line_depth = if is_closer {
            self.depth - 1
        } else {
            self.depth
        };
        if matches!(kind, TokenKind::Semi) && self.paren_for.last().copied().unwrap_or(false) {
            info.for_semi = true;
        }
        self.emit(info, text, line_depth);
        match kind {
            TokenKind::KwFor => {
                self.for_pending = true;
            }
            TokenKind::LBrace | TokenKind::LBracket => {
                self.depth += 1;
            }
            TokenKind::LParen => {
                self.depth += 1;
                self.paren_for.push(self.for_pending);
                self.for_pending = false;
            }
            TokenKind::RBrace | TokenKind::RBracket => {
                self.depth = (self.depth - 1).max(0);
            }
            TokenKind::RParen => {
                self.depth = (self.depth - 1).max(0);
                self.paren_for.pop();
            }
            _ => {}
        }
    }

    fn emit(&mut self, info: PieceInfo<'a>, text: &str, line_depth: i32) {
        if !self.emitted_any {
            // First piece: leading newlines/indent dropped, as legacy.
            self.pending_newlines = 0;
            self.after_line_comment = false;
            self.writer.append(text);
        } else if self.effective_pending() > 0 {
            let pending = self.effective_pending();
            self.pending_newlines = 0;
            self.after_line_comment = false;
            self.writer.push();
            let blanks = pending.saturating_sub(1).min(self.opts.max_blank_lines);
            for _ in 0..blanks {
                self.writer.append("\n");
            }
            let mut piece = self.indent(line_depth);
            piece.push_str(text);
            self.writer.append(&piece);
        } else {
            if let Some(prev) = &self.prev
                && need_space(prev, &info, &self.spacing)
            {
                self.writer.space();
            }
            self.writer.append(text);
        }
        self.prev = Some(info);
        self.emitted_any = true;
    }

    fn finish(self, src: &str) -> String {
        if !self.emitted_any {
            // Empty/whitespace-only input: the legacy rule
            // yields one newline when configured.
            return if self.opts.insert_final_newline && !src.is_empty() {
                "\n".to_string()
            } else {
                String::new()
            };
        }
        let mut out = join_clause_lines(&self.writer.out);
        if self.opts.insert_final_newline && !out.is_empty() && !out.ends_with('\n') {
            out.push('\n');
        }
        out
    }
}

/// Copies a quoted string starting at `index` (the opening
/// quote) into `out`; returns the index past the string.
fn copy_string(chars: &[char], mut index: usize, out: &mut String) -> usize {
    let quote = chars[index];
    out.push(quote);
    index += 1;
    while index < chars.len() {
        let inner = chars[index];
        out.push(inner);
        index += 1;
        if inner == '\\' {
            if index < chars.len() {
                out.push(chars[index]);
                index += 1;
            }
        } else if inner == quote {
            break;
        }
    }
    index
}

/// Copies a block comment starting at `index` (the `/`);
/// returns the index past it.
fn copy_block_comment(chars: &[char], mut index: usize, out: &mut String) -> usize {
    out.push_str("/*");
    index += 2;
    while index < chars.len() {
        let inner = chars[index];
        out.push(inner);
        index += 1;
        if inner == '*' && index < chars.len() && chars[index] == '/' {
            out.push('/');
            index += 1;
            break;
        }
    }
    index
}

/// The identifier word at `start`, if any.
fn word_at(chars: &[char], start: usize) -> (String, usize) {
    let mut end = start;
    while end < chars.len() && (chars[end].is_ascii_alphanumeric() || chars[end] == '_') {
        end += 1;
    }
    (chars[start..end].iter().collect(), end)
}

/// Joins `}` lines with following clause keywords. A break
/// that ends a line comment is never removed, and text
/// inside strings/comments is never rewritten.
fn join_clause_lines(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut index = 0;
    let mut last_significant = '\0';
    let mut ended_line_comment = false;
    while index < chars.len() {
        let c = chars[index];
        match c {
            '"' | '\'' => {
                index = copy_string(&chars, index, &mut out);
                last_significant = c;
                ended_line_comment = false;
            }
            '/' if index + 1 < chars.len() && chars[index + 1] == '/' => {
                while index < chars.len() && chars[index] != '\n' {
                    out.push(chars[index]);
                    index += 1;
                }
                ended_line_comment = true;
            }
            '/' if index + 1 < chars.len() && chars[index + 1] == '*' => {
                index = copy_block_comment(&chars, index, &mut out);
                ended_line_comment = false;
            }
            '\n' => {
                if !ended_line_comment && last_significant == '}' {
                    let mut lookahead = index + 1;
                    while lookahead < chars.len()
                        && matches!(chars[lookahead], '\n' | '\r' | ' ' | '\t')
                    {
                        lookahead += 1;
                    }
                    let (word, _) = word_at(&chars, lookahead);
                    if matches!(word.as_str(), "catch" | "finally" | "else") {
                        out.push(' ');
                        index = lookahead;
                        continue;
                    }
                }
                out.push('\n');
                last_significant = '\n';
                ended_line_comment = false;
                index += 1;
            }
            _ => {
                out.push(c);
                if !c.is_whitespace() {
                    last_significant = c;
                }
                ended_line_comment = false;
                index += 1;
            }
        }
    }
    out
}
