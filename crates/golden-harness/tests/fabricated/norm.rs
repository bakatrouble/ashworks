//! Normalization for the fabricated parity harness.
//!
//! Mirrors the reference generator helpers (`norm` / `canon_lines` /
//! `mask_gen_names` in each area's `gen/`): path masking, `mod=` stamps,
//! `(N bytes)` sizes, JVM `Picked up` lines, `-benchmark` timings,
//! generated-class identity-hash masks (`<HASH>`), and diagnostic
//! block-order sorting. Link-report canonicalization lives in [`super::link`].

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

/// Replace path roots with the reference placeholder tokens.
#[must_use]
pub fn mask_paths(text: &str, work: &str, flex: &str, ws: &str) -> String {
    let mut out = text.replace("\r\n", "\n");
    if !flex.is_empty() {
        out = out.replace(flex, "<FLEX_HOME>");
    }
    if !work.is_empty() {
        out = out.replace(work, "<WORKDIR>");
    }
    if !ws.is_empty() {
        out = out.replace(ws, "<WORKSPACE>");
    }
    out
}

/// Scan `input` for `needle` followed by digits and a closing quote,
/// replacing the whole match with `token` (byte-safe for UTF-8 text).
#[must_use]
pub fn mask_digits_before_bytes(input: &[u8], needle: &[u8], token: &[u8]) -> Vec<u8> {
    let mut res: Vec<u8> = Vec::with_capacity(input.len());
    let mut i = 0;
    while i < input.len() {
        if input[i..].starts_with(needle) {
            let mut j = i + needle.len();
            while j < input.len() && input[j].is_ascii_digit() {
                j += 1;
            }
            if j > i + needle.len() && j < input.len() && input[j] == b'"' {
                res.extend_from_slice(token);
                i = j + 1;
                continue;
            }
        }
        res.push(input[i]);
        i += 1;
    }
    res
}

/// Normalize stdout/stderr like the reference `norm()`: paths, `mod=`
/// stamps, `(N bytes)` sizes, benchmark counters, `Picked up` lines,
/// trailing whitespace.
#[must_use]
pub fn norm_std(text: &str, work: &str, flex: &str, ws: &str) -> String {
    let mut out = mask_paths(text, work, flex, ws);
    // link-report build stamps: mod="123" -> mod="<MOD>"; the reference's
    // no-mtime sentinel mod="-1" (virtual embed units) masks likewise.
    out = out.replace("mod=\"-1\"", "mod=\"<MOD>\"");
    let stamped = mask_digits_before_bytes(out.as_bytes(), b"mod=\"", b"mod=\"<MOD>\"");
    out = String::from_utf8(stamped).unwrap_or(out);
    // mxmlc progress: "(123 bytes)" -> "(SIZE bytes)".
    out = mask_paren_bytes(&out);
    // -benchmark counters: "12ms" -> "<N>ms", totals/memory lines masked.
    out = mask_benchmark(&out);
    let mut kept: Vec<&str> = Vec::new();
    for line in out.split('\n') {
        if line.starts_with("Picked up ") {
            continue;
        }
        kept.push(line.trim_end());
    }
    let mut joined = kept.join("\n");
    while joined.ends_with("\n\n") {
        joined.pop();
    }
    if !joined.is_empty() && !joined.ends_with('\n') {
        joined.push('\n');
    }
    joined
}

/// Mask `(<digits> bytes)` progress sizes: `(123 bytes)` -> `(SIZE bytes)`.
#[must_use]
pub fn mask_paren_bytes(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut res: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'(' {
            let mut j = i + 1;
            while j < bytes.len() && bytes[j].is_ascii_digit() {
                j += 1;
            }
            if j > i + 1 && s.get(j..).is_some_and(|t| t.starts_with(" bytes)")) {
                res.extend_from_slice(b"(SIZE bytes)");
                i = j + " bytes)".len();
                continue;
            }
        }
        res.push(bytes[i]);
        i += 1;
    }
    String::from_utf8(res).unwrap_or_else(|_| s.to_string())
}

fn mask_benchmark(s: &str) -> String {
    // "12ms" (word-boundary) -> "<N>ms".
    let bytes = s.as_bytes();
    let mut res: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() {
            let mut j = i;
            while j < bytes.len() && bytes[j].is_ascii_digit() {
                j += 1;
            }
            if s.get(j..).is_some_and(|t| t.starts_with("ms"))
                && (j + 2 >= bytes.len() || !is_word(bytes[j + 2]))
            {
                res.extend_from_slice(b"<N>ms");
                i = j + 2;
                continue;
            }
            if s.get(j..).is_some_and(|t| t.starts_with('.')) {
                let mut k = j + 1;
                while k < bytes.len() && bytes[k].is_ascii_digit() {
                    k += 1;
                }
                if s.get(k..).is_some_and(|t| t.starts_with(" seconds"))
                    && (k + 8 >= bytes.len() || !is_word(bytes[k + 8]))
                {
                    res.extend_from_slice(b"<N> seconds");
                    i = k + 8;
                    continue;
                }
            }
        }
        res.push(bytes[i]);
        i += 1;
    }
    let res = String::from_utf8(res).unwrap_or_else(|_| s.to_string());
    let mut lines: Vec<String> = Vec::new();
    for line in res.split('\n') {
        if line.starts_with("Total time:") {
            lines.push("Total time: <T>".to_string());
        } else if line.starts_with("Peak memory usage:") {
            lines.push("Peak memory usage: <MEM>".to_string());
        } else {
            lines.push(line.to_string());
        }
    }
    lines.join("\n")
}

fn is_word(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// Sort `\n\n`-separated diagnostic blocks when every block is an error or
/// warning header (JVM hash-order canonicalization, as3/css-media/link-swc
/// `canon_lines`). Idempotent: already-sorted text is unchanged.
#[must_use]
pub fn sort_diag_blocks(text: &str) -> String {
    let blocks: Vec<&str> = text
        .split("\n\n")
        .filter(|b| !b.trim().is_empty())
        .collect();
    let is_diag = |b: &str| {
        let first = b.split('\n').next().unwrap_or("");
        first.contains(": Error:") || first.contains(": Warning:")
    };
    if blocks.len() > 1 && blocks.iter().all(|b| is_diag(b)) {
        let mut sorted = blocks;
        sorted.sort_unstable();
        let out: Vec<String> = sorted.iter().map(|b| (*b).trim_end().to_string()).collect();
        let mut joined = out.join("\n\n");
        joined.push('\n');
        joined
    } else {
        text.to_string()
    }
}

/// Mask run-varying generated-class identity hashes with `<HASH>`
/// (css-media `mask_gen_names`): font embeds, CSS `Embed()` classes and
/// FXG text classes carry a fresh JVM identity hash every run.
#[must_use]
pub fn mask_gen_names(text: &str) -> String {
    let mut out = mask_gen_run(text, "__embed__font_");
    out = mask_gen_run(&out, "_class_embed_");
    mask_text_run(&out)
}

fn mask_gen_run(text: &str, marker: &str) -> String {
    let mut res = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(marker) {
        res.push_str(&rest[..at + marker.len()]);
        let mut tail = &rest[at + marker.len()..];
        // Maximal [A-Za-z0-9_] run, then strip trailing _?digits{6,} runs.
        let mut cut = tail.len();
        for (idx, ch) in tail.char_indices() {
            if !(ch.is_ascii_alphanumeric() || ch == '_') {
                cut = idx;
                break;
            }
        }
        let stem = &tail[..cut];
        tail = &tail[cut..];
        let mut base = stem;
        while let Some(us) = base.rfind('_') {
            let digits = &base[us + 1..];
            if digits.len() >= 6 && digits.bytes().all(|b| b.is_ascii_digit()) {
                base = base[..us].trim_end_matches('_');
            } else {
                break;
            }
        }
        let masked = base != stem;
        if masked && is_name_boundary(tail.chars().next()) {
            res.push_str(base.trim_end_matches('_'));
            res.push_str("_<HASH>");
        } else {
            res.push_str(stem);
        }
        rest = tail;
    }
    res.push_str(rest);
    res
}

fn mask_text_run(text: &str) -> String {
    // `<view>_Text[_]<digits>` FXG text classes. Mirrors the Python
    // bless-side rule (css-media `mask_gen_names` `_Text` alternative,
    // as in golden-harness `normalize.rs`) widened to any positive
    // digit-run length (phase-out batch 2): optional single `_`,
    // terminator in `["'.:\s,)]` — EOS and `]` never terminate, `\r`
    // does (via `\s`). Blessed suffixes are Random draws (>=6 digits);
    // live suffixes are deterministic counters (`_Text0`, …).
    let mut res = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("_Text") {
        let after = &rest[at + "_Text".len()..];
        let digit_start = after.strip_prefix('_').unwrap_or(after);
        let digits_len = digit_start.bytes().take_while(u8::is_ascii_digit).count();
        let end = rest.len() - digit_start.len() + digits_len;
        if digits_len >= 1 && is_text_boundary(rest[end..].chars().next()) {
            res.push_str(&rest[..at]);
            res.push_str("_Text<HASH>");
            rest = &rest[end..];
        } else {
            res.push_str(&rest[..at + "_Text".len()]);
            rest = after;
        }
    }
    res.push_str(rest);
    res
}

fn is_text_boundary(next: Option<char>) -> bool {
    // Python lookahead set ["'.:\s,)] with \s = ASCII whitespace; the
    // `.as["']` alternative is subsumed by '.'. EOS never matches.
    matches!(
        next,
        Some('"' | '\'' | '.' | ':' | ',' | ')' | ' ' | '\t' | '\n' | '\r' | '\u{b}' | '\u{c}')
    )
}

fn is_name_boundary(next: Option<char>) -> bool {
    matches!(
        next,
        None | Some('.' | '"' | '\'' | ':' | ',' | ')' | ']' | ' ' | '\t' | '\n')
    )
}

/// First differing line between normalized texts: `(lineno, expected, actual)`.
#[must_use]
pub fn first_diff(expected: &str, actual: &str) -> Option<(usize, String, String)> {
    let mut exp_lines = expected.split('\n');
    let mut act_lines = actual.split('\n');
    let mut lineno = 1;
    loop {
        match (exp_lines.next(), act_lines.next()) {
            (Some(e), Some(a)) => {
                if e != a {
                    return Some((lineno, e.to_string(), a.to_string()));
                }
            }
            (Some(e), None) => return Some((lineno, e.to_string(), String::new())),
            (None, Some(a)) => return Some((lineno, String::new(), a.to_string())),
            (None, None) => return None,
        }
        lineno += 1;
    }
}

/// Collapse volatile tokens (long hex, numbers) for cluster-friendly text.
#[must_use]
pub fn squash_detail(text: &str) -> String {
    const LIMIT: usize = 300;
    let bytes = text.as_bytes();
    let mut res: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() {
            let mut j = i;
            while j < bytes.len() && bytes[j].is_ascii_digit() {
                j += 1;
            }
            res.extend_from_slice(b"<N>");
            i = j;
            continue;
        }
        if bytes[i].is_ascii_hexdigit() {
            let mut j = i;
            while j < bytes.len() && bytes[j].is_ascii_hexdigit() {
                j += 1;
            }
            if j - i >= 8 {
                res.extend_from_slice(b"<HEX>");
                i = j;
                continue;
            }
        }
        res.push(bytes[i]);
        i += 1;
    }
    let mut out = String::from_utf8(res).unwrap_or_else(|_| text.to_string());
    if out.len() > LIMIT {
        let cut = out.floor_char_boundary(LIMIT);
        out.truncate(cut);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::mask_text_run;

    /// Parity vectors against the Python bless-side `_Text` rule
    /// (css-media `mask_gen_names`): identical outputs required.
    #[test]
    fn mask_text_run_matches_python_bless_rule() {
        let cases: &[(&str, &str)] = &[
            // Draws mask at quote/dot/comma/CR terminators.
            ("x14_Text906181468\"", "x14_Text<HASH>\""),
            (
                "fxg.views:x14_Text_628801229\"",
                "fxg.views:x14_Text<HASH>\"",
            ),
            ("v0_Text41855605\"", "v0_Text<HASH>\""),
            (
                "fxg/views/x14_Text_1493542420.as\"",
                "fxg/views/x14_Text<HASH>.as\"",
            ),
            ("_Text1234567,", "_Text<HASH>,"),
            ("_Text1234567\rx", "_Text<HASH>\rx"),
            ("_Text1234567.x", "_Text<HASH>.x"),
            // Counter suffixes (live port) mask like draws; `]`/EOS
            // boundaries and double underscores stay unmasked (the
            // lookahead requires a terminator char from ["'.:\s,)]
            // after at most one `_`).
            ("v0_Text41855\"", "v0_Text<HASH>\""),
            ("x14_Text0\"", "x14_Text<HASH>\""),
            ("x14_Text12.as\"", "x14_Text<HASH>.as\""),
            ("_Text1234567]", "_Text1234567]"),
            ("_Text1234567", "_Text1234567"),
            ("_Text__1234567\"", "_Text__1234567\""),
        ];
        for (raw, want) in cases {
            assert_eq!(mask_text_run(raw), *want, "{raw}");
        }
    }
}
