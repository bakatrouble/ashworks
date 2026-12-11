//! ActionScript source loading for the adapters: BOM-sniffed decoding plus
//! missing-`include` diagnostics.
//!
//! Java map: `Source.getText` charset probing and the ASC scanner's
//! `include` handling (`modules/asc/src/java/macromedia/asc/...`). Loading
//! never fails the compile on undecodable bytes (lossy fallback, so later
//! lexer errors render `�` excerpts); missing `include "file"` targets
//! error here with the reference's follow-on cascade, because the sibling
//! expansion leaves them in place and `parse_all` accepts the directive.

use crate::Source;

/// Load ActionScript source with the reference's encoding handling: BOM
/// sniffing (UTF-16LE/BE, UTF-8) with lossy fallback, so undecodable bytes
/// surface as later lexer errors (`�`) instead of an unreadable-target
/// abort. Mirrors `Source.getText` charset probing on this path only.
pub(crate) fn load_asc_text(source: &Source) -> Result<String, String> {
    if let Some(text) = &source.inline_text {
        return Ok(text.clone());
    }
    let bytes = if let Some(path) = &source.file_path {
        std::fs::read(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?
    } else {
        let path = std::path::Path::new(&source.name);
        if path.exists() {
            std::fs::read(path).map_err(|e| format!("cannot read {}: {e}", source.name))?
        } else {
            return Err(format!("no text available for {}", source.name));
        }
    };
    Ok(decode_source_bytes(&bytes))
}

/// BOM-sniffed decode of raw source bytes (UTF-16LE/BE, UTF-8-SIG, else
/// lossy UTF-8, matching the reference's `�` excerpts on bad bytes).
fn decode_source_bytes(bytes: &[u8]) -> String {
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        return utf16_decode(rest, true);
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        return utf16_decode(rest, false);
    }
    if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        return String::from_utf8_lossy(rest).into_owned();
    }
    String::from_utf8_lossy(bytes).into_owned()
}

/// Little- or big-endian UTF-16 decode with lossy fallback per unit.
fn utf16_decode(bytes: &[u8], little: bool) -> String {
    let mut units = Vec::with_capacity(bytes.len() / 2);
    let (chunks, _remainder) = bytes.as_chunks::<2>();
    for chunk in chunks {
        let unit = if little {
            u16::from_le_bytes([chunk[0], chunk[1]])
        } else {
            u16::from_be_bytes([chunk[0], chunk[1]])
        };
        units.push(unit);
    }
    String::from_utf16_lossy(&units)
}

/// Missing `include "file"` diagnostics on the original text: one
/// `Unable to open included file` error per missing target (at the quote,
/// with the absolute path), plus the reference's follow-on `expecting
/// rightbrace before {token}` cascade when another token follows the
/// directive (probed: trailing includes report only the open error).
/// Positions are 1-based original-text coordinates.
pub(crate) fn include_diagnostics(source: &Source, text: &str) -> Vec<(u32, u32, String)> {
    let base_dir = source
        .file_path
        .as_ref()
        .and_then(|path| path.parent())
        .map_or_else(
            || parent_of_name(&source.name),
            |parent| parent.to_string_lossy().into_owned(),
        );
    let mut out = Vec::new();
    for directive in find_include_directives(text) {
        let candidate = std::path::Path::new(&base_dir).join(&directive.path);
        if candidate.exists() {
            continue;
        }
        let absolute = if candidate.is_absolute() {
            candidate
        } else {
            std::env::current_dir()
                .unwrap_or_else(|_| std::path::PathBuf::from("."))
                .join(&candidate)
        };
        out.push((
            directive.line,
            directive.column,
            format!(
                "Unable to open included file: {}.",
                absolute.to_string_lossy()
            ),
        ));
        if let Some((line, column, token)) = next_token_after(text, directive.end) {
            out.push((
                line,
                column,
                format!("Syntax error: expecting rightbrace before {token}."),
            ));
        }
    }
    out
}

/// Parent directory of a source name (`"."` when there is none).
fn parent_of_name(name: &str) -> String {
    std::path::Path::new(name)
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .map_or_else(
            || ".".to_string(),
            |parent| parent.to_string_lossy().into_owned(),
        )
}

/// One `include "path"` directive: 1-based line/column of the opening
/// quote, the path, and the byte offset just past the closing quote.
struct IncludeDirective {
    line: u32,
    column: u32,
    path: String,
    end: usize,
}

/// 1-based `(line, column)` of a byte offset in `text`.
fn line_col(text: &str, offset: usize) -> (u32, u32) {
    let offset = offset.min(text.len());
    let line = u32::try_from(text[..offset].bytes().filter(|&b| b == b'\n').count())
        .unwrap_or(u32::MAX)
        .saturating_add(1);
    let column = u32::try_from(
        text[..offset]
            .rfind('\n')
            .map_or(offset, |at| offset - at - 1),
    )
    .unwrap_or(u32::MAX)
    .saturating_add(1);
    (line, column)
}

/// Comment- and string-aware `include "path"` scan (an `include` inside a
/// comment, a string literal, or after `.`/identifier characters is not a
/// directive). Single and double quotes both count. All slicing is
/// boundary-checked: byte offsets that land inside a multi-byte sequence
/// skip ahead instead of panicking.
#[allow(
    clippy::cognitive_complexity,
    reason = "single-pass byte scanner; comment/string/escape states mirror the reference lexer loop"
)]
fn find_include_directives(text: &str) -> Vec<IncludeDirective> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        // Step to the next character boundary (byte stepping can land
        // inside a multi-byte sequence after fixed-size advances).
        if text.get(i..).is_none() {
            i += 1;
            continue;
        }
        // Line comments, block comments, string literals: skip whole.
        if bytes[i] == b'/' && bytes.get(i + 1) == Some(&b'/') {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if bytes[i] == b'/' && bytes.get(i + 1) == Some(&b'*') {
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i += 2;
            continue;
        }
        if bytes[i] == b'"' || bytes[i] == b'\'' {
            let quote = bytes[i];
            i += 1;
            while i < bytes.len() && bytes[i] != quote {
                if bytes[i] == b'\\' {
                    i += 1;
                }
                i += 1;
            }
            // Step over the closing quote when terminated.
            if i < bytes.len() {
                i += 1;
            }
            continue;
        }
        if text
            .get(i..)
            .is_some_and(|rest| rest.starts_with("include"))
            && (i == 0 || !is_ident_byte(bytes[i - 1]))
            && text
                .get(i + "include".len()..)
                .is_none_or(|rest| rest.chars().next().is_none_or(|c| !is_ident_char(c)))
        {
            let mut j = i + "include".len();
            while j < bytes.len() && (bytes[j] == b' ' || bytes[j] == b'\t') {
                j += 1;
            }
            if let Some(&quote) = bytes.get(j).filter(|b| **b == b'"' || **b == b'\'') {
                let start = j + 1;
                let mut k = start;
                while k < bytes.len() && bytes[k] != quote {
                    if bytes[k] == b'\\' {
                        k += 1;
                    }
                    k += 1;
                }
                if k < bytes.len() {
                    let (line, column) = line_col(text, j);
                    if let Some(path) = text.get(start..k) {
                        out.push(IncludeDirective {
                            line,
                            column,
                            path: path.to_string(),
                            end: k + 1,
                        });
                        i = k + 1;
                        continue;
                    }
                }
            }
        }
        i += 1;
    }
    out
}

/// Whether `byte` can be part of an identifier (word-boundary check).
fn is_ident_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'$' || byte == b'.'
}

/// Whether `char` can be part of an identifier.
fn is_ident_char(char: char) -> bool {
    char.is_alphanumeric() || char == '_' || char == '$'
}

/// First significant token at or after byte `from` (skipping whitespace,
/// comments and an optional `;`): its 1-based line/column and display
/// text, or `None` at EOF / `}` (the block genuinely ends there).
fn next_token_after(text: &str, from: usize) -> Option<(u32, u32, String)> {
    let bytes = text.as_bytes();
    let mut i = from;
    loop {
        if i >= bytes.len() {
            return None;
        }
        let byte = bytes[i];
        if byte == b' ' || byte == b'\t' || byte == b'\r' || byte == b'\n' || byte == b';' {
            i += 1;
            continue;
        }
        if byte == b'/' && bytes.get(i + 1) == Some(&b'/') {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if byte == b'/' && bytes.get(i + 1) == Some(&b'*') {
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i += 2;
            continue;
        }
        if byte == b'}' {
            return None;
        }
        let (line, column) = line_col(text, i);
        let mut token = String::new();
        if byte.is_ascii_alphabetic() || byte == b'_' || byte == b'$' {
            while i < bytes.len()
                && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_' || bytes[i] == b'$')
            {
                token.push(bytes[i] as char);
                i += 1;
            }
        } else {
            token.push(byte as char);
        }
        return Some((line, column, token));
    }
}
