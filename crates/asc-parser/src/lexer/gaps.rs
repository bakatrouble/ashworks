//! Inter-token trivia gaps recorded by `tokenize_with_trivia`.
//!
//! The default tokenizers drop comments and whitespace (only spans
//! and `newline_before` survive). With recording enabled the cursor
//! notes each comment/`Other` span it skips; [`build_gaps`] then
//! slices every between-token range into classified segments whose
//! concatenation is exactly the gap text — the lossless layer the
//! NodeId-keyed trivia table (`crate::trivia`) is built from.
//! Recording is opt-in: `tokenize`/`tokenize_all` never pay for it.

use super::token::Token;

/// One piece of inter-token trivia. Segments of a gap concatenate
/// back to the exact gap text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Segment {
    /// A run of `' '`, `'\t'`, `'\r'`, `'\n'`, `'\u{C}'`.
    Whitespace(String),
    /// `// …` up to (not including) the line terminator.
    LineComment(String),
    /// `/* … */` including both delimiters, possibly multi-line
    /// (an unterminated block comment in recovery mode keeps the
    /// rest of the file as its text).
    BlockComment(String),
    /// One other skipped character: a leading BOM, a C0 control, or
    /// a recovery-skipped char. Kept verbatim, never spacing.
    Other(String),
}

/// The trivia before one token (`gaps[i]` precedes `tokens[i]`; the
/// final `Eof` gap carries trailing file trivia).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Gap {
    pub segments: Vec<Segment>,
}

impl Gap {
    /// Comments in this gap, in source order (kinds + verbatim text).
    pub fn comment_texts(&self) -> impl Iterator<Item = (bool, &str)> {
        self.segments.iter().filter_map(|seg| match seg {
            Segment::LineComment(text) => Some((true, text.as_str())),
            Segment::BlockComment(text) => Some((false, text.as_str())),
            _ => None,
        })
    }

    /// Line-terminator count over the gap's whitespace (`\r\n` once).
    #[must_use]
    pub fn newline_count(&self) -> u32 {
        self.segments.iter().fold(0, |acc, seg| match seg {
            Segment::Whitespace(text) => acc + newline_count(text),
            _ => acc,
        })
    }
}

/// Count line terminators in a whitespace run (`\r\n` counts once).
#[must_use]
pub fn newline_count(whitespace: &str) -> u32 {
    let mut count = 0_u32;
    let mut chars = whitespace.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\n' => count += 1,
            '\r' => {
                count += 1;
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
            }
            _ => {}
        }
    }
    count
}

/// A skipped span the cursor classified while recording: comment
/// starts are recorded verbatim, whitespace is derived from ranges.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mark {
    Line,
    Block,
    Other,
}

/// Slice every between-token range of `src` (leading gap before
/// token 0 through the gap before `Eof`) into classified segments.
/// `marks` are in scan order and never overlap token spans.
pub(crate) fn build_gaps(src: &str, toks: &[Token], marks: &[(usize, usize, Mark)]) -> Vec<Gap> {
    let mut gaps = Vec::with_capacity(toks.len());
    let mut prev_end = 0_usize;
    let mut mark_i = 0_usize;
    for tok in toks {
        gaps.push(Gap {
            segments: slice_gap(src, prev_end, tok.span.offset, marks, &mut mark_i),
        });
        prev_end = tok.span.end();
    }
    gaps
}

fn slice_gap(
    src: &str,
    mut pos: usize,
    end: usize,
    marks: &[(usize, usize, Mark)],
    mark_i: &mut usize,
) -> Vec<Segment> {
    let mut segments = Vec::new();
    while pos < end {
        if let Some(&(start, stop, mark)) = marks.get(*mark_i)
            && start == pos
        {
            let stop = stop.min(end);
            let text = src[pos..stop].to_string();
            match mark {
                // The cursor stops at `\n`, so a CRLF terminator
                // leaves its `\r` in the recorded span: split it
                // into trailing whitespace (concat stays exact).
                Mark::Line if text.ends_with('\r') => {
                    segments.push(Segment::LineComment(text[..text.len() - 1].to_string()));
                    segments.push(Segment::Whitespace("\r".to_string()));
                }
                Mark::Line => segments.push(Segment::LineComment(text)),
                Mark::Block => segments.push(Segment::BlockComment(text)),
                Mark::Other => segments.push(Segment::Other(text)),
            }
            pos = stop;
            *mark_i += 1;
            continue;
        }
        let rest = &src[pos..end];
        let Some(ch) = rest.chars().next() else {
            break;
        };
        if matches!(ch, ' ' | '\t' | '\r' | '\n' | '\u{C}') {
            let stop = rest
                .char_indices()
                .find(|(off, c)| {
                    !matches!(c, ' ' | '\t' | '\r' | '\n' | '\u{C}')
                        || *off > 0
                            && marks
                                .get(*mark_i)
                                .is_some_and(|(start, _, _)| *start == pos + off)
                })
                .map_or(rest.len(), |(off, _)| off);
            segments.push(Segment::Whitespace(rest[..stop].to_string()));
            pos += stop;
        } else {
            segments.push(Segment::Other(ch.to_string()));
            pos += ch.len_utf8();
        }
    }
    segments
}
