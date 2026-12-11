use crate::lexer::Span;

// ---------- bad metadata: textual `[...]` scan ----------

pub(crate) struct MetaHit {
    pub(crate) line: u32,
    pub(crate) col: u32,
}

/// `[...]` in metadata position (previous significant char opens a block,
/// ends a statement, or starts the file), outside strings/comments and
/// outside real array/computed nodes, whose content is not a metadata name.
#[allow(
    clippy::cognitive_complexity,
    reason = "byte scanner over six lexer states: string, line/block comments, nesting, escapes"
)]
pub(crate) fn find_metadata_spans(text: &str, arrays: &[Span]) -> Vec<MetaHit> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    let mut line_comment = false;
    let mut block_comment = false;
    let mut string: Option<u8> = None;
    // Previous significant byte + whether any lives outside trivia.
    let mut prev_sig: Option<u8> = None;
    while i < bytes.len() {
        let b = bytes[i];
        if line_comment {
            if b == b'\n' {
                line_comment = false;
            }
            i += 1;
            continue;
        }
        if block_comment {
            if b == b'*' && bytes.get(i + 1) == Some(&b'/') {
                block_comment = false;
                i += 2;
            } else {
                i += 1;
            }
            continue;
        }
        if let Some(q) = string {
            if b == b'\\' {
                i += 2;
                continue;
            }
            if b == q {
                string = None;
            }
            i += 1;
            continue;
        }
        if b == b'/' && bytes.get(i + 1) == Some(&b'/') {
            line_comment = true;
            i += 2;
            continue;
        }
        if b == b'/' && bytes.get(i + 1) == Some(&b'*') {
            block_comment = true;
            i += 2;
            continue;
        }
        if b == b'"' || b == b'\'' {
            string = Some(b);
            i += 1;
            continue;
        }
        if b == b'['
            && matches!(prev_sig, None | Some(b'{' | b'}' | b';'))
            && !in_spans(arrays, line_col(text, i))
        {
            if let Some((content, end)) = balanced_bracket(bytes, i) {
                if !is_metadata_name(&content) {
                    let (line, col) = line_col(text, i);
                    out.push(MetaHit { line, col: col + 1 });
                }
                i = end;
                prev_sig = Some(b']');
                continue;
            }
        }
        if !b.is_ascii_whitespace() {
            prev_sig = Some(b);
        }
        i += 1;
    }
    out
}

fn in_spans(arrays: &[Span], pos: (u32, u32)) -> bool {
    arrays.iter().any(|s| {
        if s.line != pos.0 {
            return false;
        }
        let len = u32::try_from(s.len).unwrap_or(u32::MAX);
        pos.1 >= s.column && pos.1 < s.column.saturating_add(len)
    })
}

fn line_col(text: &str, offset: usize) -> (u32, u32) {
    let clamped = offset.min(text.len());
    let line = text[..clamped].matches('\n').count() + 1;
    let col = clamped - text[..clamped].rfind('\n').map_or(0, |at| at + 1) + 1;
    (
        u32::try_from(line).unwrap_or(u32::MAX),
        u32::try_from(col).unwrap_or(u32::MAX),
    )
}

/// Content between balanced brackets starting at `open` (quote-aware).
fn balanced_bracket(bytes: &[u8], open: usize) -> Option<(String, usize)> {
    let mut depth = 0;
    let mut quote: Option<u8> = None;
    let mut i = open;
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = quote {
            if b == b'\\' {
                i += 2;
                continue;
            }
            if b == q {
                quote = None;
            }
            i += 1;
            continue;
        }
        match b {
            b'"' | b'\'' => quote = Some(b),
            b'[' => depth += 1,
            b']' => {
                depth -= 1;
                if depth == 0 {
                    let content = String::from_utf8_lossy(&bytes[open + 1..i]).into_owned();
                    return Some((content, i + 1));
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

/// Metadata names start with an identifier (`[Bindable]`, `[SWF(...)]`);
/// anything else (`[123]`) is invalid.
fn is_metadata_name(content: &str) -> bool {
    content
        .trim_start()
        .chars()
        .next()
        .is_some_and(|c| c == '_' || c == '$' || c.is_alphabetic())
}
