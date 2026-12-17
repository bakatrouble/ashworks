// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.xfl.shapefixer.PathConverterApp`.
//!
//! The Java class is a Swing demo (`main` with
//! two text areas); the GUI shell is not ported.
//! The two text conversions it wires to document
//! listeners are ported as pure functions.
//! Regex replacements are hand-scanned (no
//! regex dependency in the workspace); Java
//! `Integer.parseInt(...,16)` overflow throws
//! become wrapping `u32 as i32` casts (values
//! upstream are 24-bit fixed point by
//! construction).

/// Fixed-point decimal format: integer part
/// plus fraction digits / 256, rendered like
/// Java `DecimalFormat("0.##")` (English,
/// grouping off, half-even rounding).
fn format_decimal_2(value: f64) -> String {
    let rounded = (value * 100.0).round_ties_even() / 100.0;
    let text = format!("{rounded:.2}");
    let trimmed = text.trim_end_matches('0').trim_end_matches('.');
    if trimmed.is_empty() || trimmed == "-" {
        "0".to_string()
    } else {
        trimmed.to_string()
    }
}

/// Strips ` *<Edge .* edges="` prefixes up to
/// the last ` edges="` on each line (Java
/// `replaceAll(" *<Edge .* edges=\\"", "")`).
fn strip_edge_prefixes(text: &str) -> String {
    let mut result = String::with_capacity(text.len());
    let bytes = text.as_bytes();
    let mut i = 0_usize;
    while i < bytes.len() {
        // Find `<Edge ` at or after i on this line.
        let line_end = memchr_line_end(bytes, i);
        let mut search = i;
        let mut removed: Option<(usize, usize)> = None;
        while search < line_end {
            if text[search..line_end].starts_with("<Edge ") {
                // Greedy `.*` to the last ` edges="` on the line.
                let tail = &text[search..line_end];
                if let Some(pos) = tail.rfind(" edges=\"") {
                    let mut match_start = search;
                    while match_start > i && bytes[match_start - 1] == b' ' {
                        match_start -= 1;
                    }
                    removed = Some((match_start, search + pos + " edges=\"".len()));
                    break;
                }
                break;
            }
            search += 1;
            // Keep UTF-8 boundaries: only ASCII '<' can start a match.
            while search < line_end && !bytes[search].is_ascii() {
                search += text[search..line_end]
                    .chars()
                    .next()
                    .map_or(1, char::len_utf8);
            }
        }
        if let Some((match_start, match_end)) = removed {
            result.push_str(&text[i..match_start]);
            i = match_end;
        } else {
            result.push_str(&text[i..line_end]);
            i = line_end;
        }
        if i < bytes.len() && bytes[i] == b'\n' {
            result.push('\n');
            i += 1;
        }
    }
    result
}

fn memchr_line_end(bytes: &[u8], from: usize) -> usize {
    let mut i = from;
    while i < bytes.len() {
        if bytes[i] == b'\n' {
            return i;
        }
        i += 1;
    }
    bytes.len()
}

fn is_upper_hex(byte: u8) -> bool {
    byte.is_ascii_digit() || (b'A'..=b'F').contains(&byte)
}

/// Rewrites `#HEX.HEX` fixed-point numbers to
/// decimals (Java conversion loop).
fn rewrite_hex_fractions(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut result = String::with_capacity(text.len());
    let mut i = 0_usize;
    let mut copied_from = 0_usize;
    while i < bytes.len() {
        if bytes[i] == b'#' {
            let mut j = i + 1;
            while j < bytes.len() && is_upper_hex(bytes[j]) {
                j += 1;
            }
            if j > i + 1 && j < bytes.len() && bytes[j] == b'.' {
                let mut k = j + 1;
                while k < bytes.len() && is_upper_hex(bytes[k]) {
                    k += 1;
                }
                if k > j + 1 {
                    let p1_text = &text[i + 1..j];
                    let p2_text = &text[j + 1..k];
                    let p1_raw = u32::from_str_radix(p1_text, 16).unwrap_or(u32::MAX);
                    let p2 = u32::from_str_radix(p2_text, 16).unwrap_or(u32::MAX);
                    let mut p1 = p1_raw.cast_signed();
                    if p1_raw & 0x80_0000 != 0 {
                        p1 |= 0xFF00_0000_u32.cast_signed();
                    }
                    #[allow(
                        clippy::cast_precision_loss,
                        reason = "Java (double)p1 + p2/256.0 conversion"
                    )]
                    let value = f64::from(p1) + f64::from(p2) / 256.0;
                    result.push_str(&text[copied_from..i]);
                    result.push_str(&format_decimal_2(value));
                    i = k;
                    copied_from = k;
                    continue;
                }
            }
        }
        i += 1;
    }
    result.push_str(&text[copied_from..]);
    result
}

/// FLA `<Edge>` text to path text (Java first
/// text area conversion): strips Edge wrappers,
/// rewrites hex fixed-point coordinates, then
/// maps `!`→`M`, `|`→`L`, `[`→`Q`.
#[must_use]
pub fn edge_text_to_path(text: &str) -> String {
    let stripped = strip_edge_prefixes(text).replace("\"/>", "");
    let rewritten = rewrite_hex_fractions(&stripped);
    rewritten
        .replace('!', "M")
        .replace('|', "L")
        .replace('[', "Q")
}

/// Path text back to FLA markers (Java second
/// text area conversion): `M`→`!`, `L`→`|`,
/// `Q`→`[`.
#[must_use]
pub fn path_to_edge_text(text: &str) -> String {
    text.replace('M', "!").replace('L', "|").replace('Q', "[")
}
