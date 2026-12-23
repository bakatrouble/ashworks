// SPDX-License-Identifier: LGPL-3.0-or-later
//! Numeric literal matchers of the AMF lexer port (split
//! from `amf_lexer/mod.rs` for the 400-line layout limit;
//! longest-match semantics per `amf.flex`).

pub(super) fn match_dec_integer(rest: &str) -> Option<usize> {
    let chars: Vec<char> = rest.chars().collect();
    if chars.first() == Some(&'0') {
        return Some(1);
    }
    let mut i = 0;
    if chars.first() == Some(&'-') {
        i = 1;
    }
    match chars.get(i) {
        Some(ch) if ('1'..='9').contains(ch) => {
            let mut len = i + 1;
            while chars.get(len).is_some_and(char::is_ascii_digit) {
                len += 1;
            }
            Some(len)
        }
        _ => None,
    }
}

pub(super) fn match_hex_integer(rest: &str) -> Option<usize> {
    let chars: Vec<char> = rest.chars().collect();
    if chars.first() != Some(&'0') {
        return None;
    }
    match chars.get(1) {
        Some('x' | 'X') => {}
        _ => return None,
    }
    // Pattern `0* {HexDigit}{1,8}`: brute-force the split
    // between the zero run and the counted hex digits
    // (longest overall match wins).
    let zero_run = chars[2..].iter().take_while(|c| **c == '0').count();
    let mut best: Option<usize> = None;
    for zeros in 0..=zero_run {
        let start = 2 + zeros;
        let run = chars[start..]
            .iter()
            .take_while(|c| c.is_ascii_hexdigit())
            .count();
        if run >= 1 {
            let total = start + run.min(8);
            best = Some(best.map_or(total, |b| b.max(total)));
        }
    }
    best
}

pub(super) fn match_octal_integer(rest: &str) -> Option<usize> {
    let chars: Vec<char> = rest.chars().collect();
    let zero_run = chars.iter().take_while(|c| **c == '0').count();
    if zero_run == 0 {
        return None;
    }
    // Pattern `0+ [1-3]? {OctDigit}{1,15}`: brute-force the
    // zero-run split and the optional [1-3] (longest wins).
    let mut best: Option<usize> = None;
    for zeros in 1..=zero_run {
        for use_range_digit in [false, true] {
            let mut start = zeros;
            if use_range_digit {
                match chars.get(start) {
                    Some('1'..='3') => start += 1,
                    _ => continue,
                }
            }
            let run = chars[start..]
                .iter()
                .take_while(|c| ('0'..='7').contains(c))
                .count();
            if run >= 1 {
                let total = start + run.min(15);
                best = Some(best.map_or(total, |b| b.max(total)));
            }
        }
    }
    best
}

pub(super) fn match_double_literal(rest: &str) -> Option<usize> {
    let chars: Vec<char> = rest.chars().collect();
    let mut i = 0;
    if chars.first() == Some(&'-') {
        i = 1;
    }
    let digits = |mut j: usize| -> usize {
        while chars.get(j).is_some_and(char::is_ascii_digit) {
            j += 1;
        }
        j
    };
    let start_digits = i;
    let after_int = digits(i);
    let mut end: Option<usize> = None;
    if after_int > start_digits {
        if chars.get(after_int) == Some(&'.') {
            // FLit1: [0-9]+ "." [0-9]*
            end = Some(digits(after_int + 1));
        } else {
            // FLit3: [0-9]+
            end = Some(after_int);
        }
    } else if chars.get(i) == Some(&'.') {
        let after_frac = digits(i + 1);
        if after_frac > i + 1 {
            end = Some(after_frac);
        }
    }
    let mut end = end?;
    if matches!(chars.get(end), Some('e' | 'E')) {
        let mut j = end + 1;
        if matches!(chars.get(j), Some('+' | '-')) {
            j += 1;
        }
        let exp_digits_start = j;
        j = digits(j);
        if j > exp_digits_start {
            end = j;
        }
    }
    Some(end)
}
