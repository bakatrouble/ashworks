//! `@Embed(...)` scraping for MXML attribute values (the `[Embed]`
//! equivalent inside `source="@Embed(...)"`).

use ash_media::EmbedMeta;

/// Scrape `@Embed(...)` attribute blocks from MXML source text. Returns
/// one [`EmbedMeta`] per block in source order with dummy positions (MXML
/// transcoding diagnostics carry no line or column).
pub(crate) fn scrape_mxml_embeds(text: &str) -> Vec<EmbedMeta> {
    let mut out = Vec::new();
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let Some(rel) = text[i..].find("@Embed") else {
            break;
        };
        let mut j = i + rel + "@Embed".len();
        while j < bytes.len() && bytes[j].is_ascii_whitespace() {
            j += 1;
        }
        if bytes.get(j) != Some(&b'(') {
            i = j;
            continue;
        }
        let Some(close) = match_paren(text, j) else {
            break;
        };
        let (args, positional) = split_embed_params(&text[j + 1..close]);
        out.push(EmbedMeta {
            line: 0,
            col: 0,
            args,
            positional,
        });
        i = close + 1;
    }
    out
}

/// Offset of the `)` matching the `(` at `open` (quote-aware), or `None`
/// when unbalanced.
fn match_paren(text: &str, open: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut depth = 0usize;
    let mut quote: Option<u8> = None;
    let mut i = open;
    while i < bytes.len() {
        let byte = bytes[i];
        if let Some(q) = quote {
            if byte == b'\\' {
                i += 1;
            } else if byte == q {
                quote = None;
            }
        } else if byte == b'"' || byte == b'\'' {
            quote = Some(byte);
        } else if byte == b'(' {
            depth += 1;
        } else if byte == b')' {
            depth -= 1;
            if depth == 0 {
                return Some(i);
            }
        }
        i += 1;
    }
    None
}

/// Split an `@Embed(...)` argument list into named and positional params
/// (top-level commas, quote-aware; surrounding quotes stripped).
fn split_embed_params(inner: &str) -> (Vec<(String, String)>, Vec<String>) {
    let mut args = Vec::new();
    let mut positional = Vec::new();
    for piece in split_top_level(inner, b',') {
        let piece = piece.trim();
        if piece.is_empty() {
            continue;
        }
        if let Some(eq) = top_level_eq(piece) {
            let name = piece[..eq].trim().to_string();
            let value = strip_quotes(piece[eq + 1..].trim());
            if !name.is_empty() {
                args.push((name, value));
            }
        } else {
            positional.push(strip_quotes(piece));
        }
    }
    (args, positional)
}

/// Split on a separator at paren depth zero (quote-aware).
fn split_top_level(text: &str, sep: u8) -> Vec<&str> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut depth = 0usize;
    let mut quote: Option<u8> = None;
    let mut i = 0;
    while i < bytes.len() {
        let byte = bytes[i];
        if let Some(q) = quote {
            if byte == b'\\' {
                i += 1;
            } else if byte == q {
                quote = None;
            }
        } else if byte == b'"' || byte == b'\'' {
            quote = Some(byte);
        } else if byte == b'(' {
            depth += 1;
        } else if byte == b')' {
            depth = depth.saturating_sub(1);
        } else if byte == sep && depth == 0 {
            out.push(&text[start..i]);
            start = i + 1;
        }
        i += 1;
    }
    out.push(&text[start..]);
    out
}

/// Offset of the top-level `=` in one argument piece, if any.
fn top_level_eq(piece: &str) -> Option<usize> {
    let bytes = piece.as_bytes();
    let mut depth = 0usize;
    let mut quote: Option<u8> = None;
    let mut i = 0;
    while i < bytes.len() {
        let byte = bytes[i];
        if let Some(q) = quote {
            if byte == b'\\' {
                i += 1;
            } else if byte == q {
                quote = None;
            }
        } else if byte == b'"' || byte == b'\'' {
            quote = Some(byte);
        } else if byte == b'(' {
            depth += 1;
        } else if byte == b')' {
            depth = depth.saturating_sub(1);
        } else if byte == b'=' && depth == 0 {
            return Some(i);
        }
        i += 1;
    }
    None
}

/// Strip one pair of surrounding single or double quotes.
fn strip_quotes(value: &str) -> String {
    let bytes = value.as_bytes();
    if bytes.len() >= 2
        && (bytes[0] == b'\'' || bytes[0] == b'"')
        && bytes[bytes.len() - 1] == bytes[0]
    {
        value[1..value.len() - 1].to_string()
    } else {
        value.to_string()
    }
}
