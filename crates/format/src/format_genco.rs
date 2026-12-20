//! Genco lowering of the token-stream formatter.
//!
//! The legacy emitter (`format.rs` `Formatter`) decides, per
//! piece: new line or same line, blank-line count (capped),
//! indent string, and the intra-line separator (`need_space`).
//! This module replicates those decisions 1:1 onto a
//! `genco_lang_as3::Tokens` stream instead of a `String`:
//!
//! - one raw literal fragment per piece (token/comment text
//!   verbatim, interiors untouched);
//! - a line break is `Tokens::push` (pending single newline)
//!   plus one raw `"\n"` literal per capped blank line;
//! - the indent string prefixes the piece literal (genco's own
//!   indent level stays 0, so its machinery never forces a
//!   break the never-join/split guarantee forbids — genco
//!   `indent()` tokens call `push()` internally);
//! - a same-line separator is one `Tokens::space`.
//!
//! Genco renders pending whitespace only when the next literal
//! flushes, raw literals pass through byte-identical, and a
//! trailing `push` with nothing after it is dropped — the same
//! observable behaviour as the legacy string writer. Rendered
//! via `genco_lang_as3::FormatOptions::format_file`, which owns the
//! final-newline rule. Item-oriented genco options (brace
//! placement, else lines, semicolon/comma spaces, …) govern
//! generated items and are inert here (no items are built);
//! only the mapped fields below reach the output.

use crate::format::FormatOptions;
use ash_asc_parser::lexer::{Token, TokenKind};
use ash_lint::error::FormatError;
use ash_lint::spacing::{PieceInfo, SpacingOptions, need_space};
use ash_lint::trivia::{Segment, newline_count, split_gap, token_text};

/// Prototype options mapped onto genco-as3's Royale-mirroring
/// `FormatOptions`. `max_preserve_new_lines` mirrors
/// `max_blank_lines` for parity of intent; the lowering itself
/// caps blank lines with raw newline literals (genco's
/// preserved-breaks notion applies to generated items, and its
/// `Push`/`Line` vocabulary caps at one blank line).
#[must_use]
pub fn genco_options(opts: &FormatOptions) -> genco_lang_as3::FormatOptions {
    genco_lang_as3::FormatOptions {
        insert_spaces: opts.use_spaces,
        tab_size: opts.tab_size,
        max_preserve_new_lines: opts.max_blank_lines,
        insert_final_new_line: opts.insert_final_newline,
        ..genco_lang_as3::FormatOptions::default()
    }
}

/// Lower the lexed token stream (with trivia gaps) to genco
/// tokens and render. Mirrors the legacy `Formatter` state
/// machine in `format.rs` decision for decision.
pub(crate) fn render_genco(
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
    let rendered = genco_options(opts)
        .format_file(&lower.tokens)
        .map_err(|e| FormatError::Unsupported(format!("genco render failed: {e}")))?;
    Ok(lower.finish(rendered, src))
}

struct Lowerer<'a> {
    opts: &'a FormatOptions,
    tokens: genco_lang_as3::Tokens,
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
            tokens: genco_lang_as3::Tokens::new(),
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
            self.tokens.append(text.to_string());
        } else if self.effective_pending() > 0 {
            let pending = self.effective_pending();
            self.pending_newlines = 0;
            self.after_line_comment = false;
            self.tokens.push();
            let blanks = pending.saturating_sub(1).min(self.opts.max_blank_lines);
            for _ in 0..blanks {
                self.tokens.append("\n");
            }
            let mut piece = self.indent(line_depth);
            piece.push_str(text);
            self.tokens.append(piece);
        } else {
            if let Some(prev) = &self.prev
                && need_space(prev, &info, &self.spacing)
            {
                self.tokens.space();
            }
            self.tokens.append(text.to_string());
        }
        self.prev = Some(info);
        self.emitted_any = true;
    }

    fn finish(self, rendered: String, src: &str) -> String {
        if !self.emitted_any {
            // Empty/whitespace-only input: genco renders "", the
            // legacy rule yields one newline when configured.
            return if self.opts.insert_final_newline && !src.is_empty() {
                "\n".to_string()
            } else {
                String::new()
            };
        }
        rendered
    }
}
