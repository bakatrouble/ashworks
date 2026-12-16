//! The slice-1 AS3 formatter: a token-stream rewriter over the
//! lossless trivia layer (`trivia` module), gated on a successful
//! parse by `asc-frontend`.
//!
//! What it normalizes (and only this — see
//! `docs/workflow/formatter-linter.md` for the gap list):
//!
//! - indentation of every line from `{`/`[`/`(` nesting depth
//!   (a line whose first token is a closer dedents one level);
//! - intra-line horizontal whitespace, via `spacing` (runs collapse
//!   to one space or none, never a merge hazard);
//! - blank lines, capped at [`FormatOptions::max_blank_lines`]
//!   (leading blank lines are dropped);
//! - line endings normalized to `\n` (inside block comments, XML
//!   literals, and string tokens the bytes are verbatim anyway);
//! - one final newline, if configured.
//!
//! What it never does: join or split lines (so every token keeps its
//! `newline_before` flag and ASI behaviour is unchanged), move a
//! comment to a different line, or alter any token's text. Comments
//! keep their line relationship: trailing comments stay trailing,
//! own-line comments stay on their own line, and multi-line block
//! comments and XML literals are emitted verbatim (their interior
//! lines are not reindented).

use crate::error::FormatError;
use crate::spacing::{PieceInfo, need_space};
use crate::trivia::{Segment, newline_count, split_gap, token_text};
use asc_frontend::lexer::{TokenKind, tokenize};
use asc_frontend::parser::parse;

/// Formatting choices for the prototype. The names mirror Royale's
/// `asformat` options where the behaviour corresponds; defaults that
/// diverge from Royale's are flagged.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormatOptions {
    /// Royale `insert-spaces` (default `false` there and here):
    /// indent with spaces instead of tabs.
    pub use_spaces: bool,
    /// Spaces per indent level when `use_spaces` is set (Royale
    /// `tab-size`, default 4). `0` is clamped to 1 when spaces are
    /// in use; ignored for tab indentation in this prototype.
    pub tab_size: usize,
    /// Maximum blank lines preserved between lines (Royale
    /// `max-preserve-new-lines`, default 2).
    pub max_blank_lines: usize,
    /// End the output with a final newline. Royale's
    /// `insert-final-new-line` defaults to `false`; the prototype
    /// defaults to `true` so `--check` has a stable canonical form.
    pub insert_final_newline: bool,
}

impl Default for FormatOptions {
    fn default() -> Self {
        Self {
            use_spaces: false,
            tab_size: 4,
            max_blank_lines: 2,
            insert_final_newline: true,
        }
    }
}

/// Format one AS3 compilation unit. Fails with the first lex/parse
/// diagnostic when the input does not parse; never returns a partial
/// or guessed formatting.
///
/// Rendering goes through the genco lowering (`format_genco`),
/// which replicates this module's emit decisions onto
/// `genco_as3::Tokens`; any genco render failure falls back to
/// the legacy string writer ([`format_source_legacy`]), whose
/// output the lowering is differential-tested against.
pub fn format_source(src: &str, opts: &FormatOptions) -> Result<String, FormatError> {
    // Gate on the driver's single-error pipeline first: `parse`
    // maps lex diagnostics to `ParseError` (see
    // `parse_with_defines`), so a refusal here carries exactly the
    // diagnostic `parse()` returns. A successful parse implies the
    // strict tokenize below also succeeds.
    parse(src)?;
    let toks = tokenize(src)?;
    match crate::format_genco::render_genco(src, &toks, opts) {
        Ok(rendered) => Ok(rendered),
        Err(_) => format_legacy(src, &toks, opts),
    }
}

/// The pre-genco token-stream formatter (string writer), kept as
/// the fallback for [`format_source`] and the differential oracle
/// for the genco lowering.
pub fn format_source_legacy(src: &str, opts: &FormatOptions) -> Result<String, FormatError> {
    parse(src)?;
    let toks = tokenize(src)?;
    format_legacy(src, &toks, opts)
}

fn format_legacy(
    src: &str,
    toks: &[asc_frontend::lexer::Token],
    opts: &FormatOptions,
) -> Result<String, FormatError> {
    let mut fmt = Formatter::new(opts);
    let mut prev_end = 0usize;
    for tok in toks {
        if matches!(tok.kind, TokenKind::Eof) {
            break;
        }
        fmt.gap(&src[prev_end..tok.span.offset])?;
        let text = token_text(src, tok);
        fmt.piece(PieceInfo::token(&tok.kind, text), text, &tok.kind);
        prev_end = tok.span.end();
    }
    fmt.gap(&src[prev_end..])?;
    Ok(fmt.finish(src))
}

/// `true` when `src` is already formatted under `opts`.
pub fn is_formatted(src: &str, opts: &FormatOptions) -> Result<bool, FormatError> {
    Ok(format_source(src, opts)? == src)
}

/// Line state while emitting.
#[derive(Clone, Copy, PartialEq, Eq)]
enum LineState {
    /// Nothing emitted yet (start of file).
    Start,
    /// A newline and this line's indent are already emitted.
    AtLineStart,
    /// At least one piece is on the current line.
    InLine,
}

struct Formatter<'a> {
    opts: &'a FormatOptions,
    out: String,
    state: LineState,
    /// Brace/bracket/paren depth from tokens emitted so far.
    depth: i32,
    /// Newlines seen in whitespace since the last piece.
    pending_newlines: usize,
    /// The last piece was a line comment: a following piece must
    /// start a new line even if the whitespace held no terminator
    /// (only possible at EOF, but the rule keeps the state honest).
    after_line_comment: bool,
    prev: Option<PieceInfo<'a>>,
    emitted_any: bool,
}

impl<'a> Formatter<'a> {
    fn new(opts: &'a FormatOptions) -> Self {
        Self {
            opts,
            out: String::new(),
            state: LineState::Start,
            depth: 0,
            pending_newlines: 0,
            after_line_comment: false,
            prev: None,
            emitted_any: false,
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

    /// End the current line and start a new one at `line_depth`,
    /// honouring the blank-line cap. Leading newlines (before the
    /// first piece) are dropped.
    fn flush_line(&mut self, line_depth: i32) {
        let pending = self.effective_pending();
        self.pending_newlines = 0;
        self.after_line_comment = false;
        if self.state == LineState::Start || pending == 0 {
            return;
        }
        self.out.push('\n');
        let blanks = pending.saturating_sub(1).min(self.opts.max_blank_lines);
        for _ in 0..blanks {
            self.out.push('\n');
        }
        let indent = self.indent(line_depth);
        self.out.push_str(&indent);
        self.state = LineState::AtLineStart;
    }

    /// Emit one inter-token gap: whitespace becomes pending newlines,
    /// comments and other trivia become pieces.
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
                    // The comment's own terminator lives in the next
                    // whitespace segment; `effective_pending` floors
                    // at 1 so the next piece starts a new line.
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

    /// Emit a token piece, updating nesting depth afterwards.
    fn piece(&mut self, info: PieceInfo<'a>, text: &str, kind: &TokenKind) {
        let is_closer = matches!(
            kind,
            TokenKind::RBrace | TokenKind::RBracket | TokenKind::RParen
        );
        let line_depth = if is_closer {
            self.depth - 1
        } else {
            self.depth
        };
        self.emit(info, text, line_depth);
        match kind {
            TokenKind::LBrace | TokenKind::LBracket | TokenKind::LParen => {
                self.depth += 1;
            }
            TokenKind::RBrace | TokenKind::RBracket | TokenKind::RParen => {
                self.depth = (self.depth - 1).max(0);
            }
            _ => {}
        }
    }

    /// Shared emission path: newline handling first, then the
    /// same-line separator, then the verbatim text.
    fn emit(&mut self, info: PieceInfo<'a>, text: &str, line_depth: i32) {
        match self.state {
            LineState::Start => {
                // First piece of the file: leading blank lines and
                // indent are dropped (depth is 0 here by construction).
                self.pending_newlines = 0;
                self.after_line_comment = false;
            }
            LineState::AtLineStart => {
                // Indent already emitted by `flush_line`; any pending
                // newlines were consumed there. (Pieces arriving in
                // this state are the first on their line.)
                self.pending_newlines = 0;
                self.after_line_comment = false;
            }
            LineState::InLine => {
                if self.effective_pending() > 0 {
                    self.flush_line(line_depth);
                } else if let Some(prev) = &self.prev
                    && need_space(prev, &info)
                {
                    self.out.push(' ');
                }
            }
        }
        self.out.push_str(text);
        self.state = LineState::InLine;
        self.prev = Some(info);
        self.emitted_any = true;
    }

    fn finish(mut self, src: &str) -> String {
        if !self.emitted_any {
            // Empty or whitespace-only input.
            return if self.opts.insert_final_newline && !src.is_empty() {
                "\n".to_string()
            } else {
                String::new()
            };
        }
        if self.opts.insert_final_newline && !self.out.ends_with('\n') {
            self.out.push('\n');
        }
        self.out
    }
}
