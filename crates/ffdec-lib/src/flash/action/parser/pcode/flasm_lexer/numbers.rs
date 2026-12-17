// SPDX-License-Identifier: LGPL-3.0-or-later
//! Number-literal length matchers and Java parse helpers
//! for the pcode lexer (split of `flasm_lexer` for the
//! <400-line layout gate; `.flex:112-132` definitions).

pub(super) fn starts_with(input: &[char], word: &str) -> bool {
    word.chars().count() <= input.len() && input.iter().zip(word.chars()).all(|(a, b)| a == &b)
}

/// `PositiveNumberLiteral = 0 | [1-9][0-9]*` (`.flex:113`).
pub(super) fn positive_number_len(input: &[char]) -> Option<usize> {
    match input.first() {
        Some('0') => Some(1),
        Some(c) if c.is_ascii_digit() && *c != '0' => {
            let mut len = 0;
            while input.get(len).is_some_and(char::is_ascii_digit) {
                len += 1;
            }
            Some(len)
        }
        _ => None,
    }
}

/// `NumberLiteral` length (`.flex:116`): positive, or `-`
/// followed by a positive literal.
pub(super) fn int_len(input: &[char]) -> Option<usize> {
    if input.first() == Some(&'-') {
        positive_number_len(&input[1..]).map(|len| len + 1)
    } else {
        positive_number_len(input)
    }
}

/// Hex literal length: `0[xX]{HexDigit}+` (`.flex:169`).
pub(super) fn hex_len(input: &[char]) -> Option<usize> {
    if input.first() == Some(&'0')
        && matches!(input.get(1), Some('x' | 'X'))
        && input.get(2).is_some_and(char::is_ascii_hexdigit)
    {
        let mut len = 2;
        while input.get(len).is_some_and(char::is_ascii_hexdigit) {
            len += 1;
        }
        Some(len)
    } else {
        None
    }
}

/// `FloatLiteral` length (`.flex:119-124`):
/// `"NaN" | {Infinity} | -?((FLit1|FLit2|FLit3) Exponent?)`.
pub(super) fn float_lit_len(input: &[char]) -> Option<usize> {
    if starts_with(input, "NaN") {
        return Some(3);
    }
    if starts_with(input, "-Infinity") {
        return Some(9);
    }
    if starts_with(input, "Infinity") {
        return Some(8);
    }
    let mut idx = 0;
    if input.first() == Some(&'-') {
        idx = 1;
    }
    let body_start = idx;
    let mut digits = 0;
    while input.get(idx).is_some_and(char::is_ascii_digit) {
        idx += 1;
        digits += 1;
    }
    let body_len = if input.get(idx) == Some(&'.') && digits > 0 {
        // FLit1 = [0-9]+ '.' [0-9]*
        let mut len = digits + 1;
        while input
            .get(body_start + len)
            .is_some_and(char::is_ascii_digit)
        {
            len += 1;
        }
        len
    } else if input.get(body_start) == Some(&'.')
        && input.get(body_start + 1).is_some_and(char::is_ascii_digit)
    {
        // FLit2 = '.' [0-9]+
        let mut len = 1;
        while input
            .get(body_start + len)
            .is_some_and(char::is_ascii_digit)
        {
            len += 1;
        }
        len
    } else if digits > 0 {
        // FLit3 = [0-9]+
        digits
    } else {
        return None;
    };
    let mut total = body_start + body_len;
    // Exponent = [eE] [+-]? [0-9]+ (optional, whole or not at all)
    if matches!(input.get(total), Some('e' | 'E')) {
        let mut exp_len = 1;
        if matches!(input.get(total + 1), Some('+' | '-')) {
            exp_len += 1;
        }
        let digit_start = total + exp_len;
        if input.get(digit_start).is_some_and(char::is_ascii_digit) {
            while input
                .get(digit_start + exp_len - 1)
                .is_some_and(char::is_ascii_digit)
            {
                exp_len += 1;
            }
            total += exp_len;
        }
    }
    Some(total)
}

/// Candidate kinds of the `PARAMETERS` word/number rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum WordKind {
    Hex,
    Int,
    FloatF,
    Double,
    True,
    False,
    Null,
    Undefined,
    Register,
    Constant,
    Identifier,
}

/// Java `Long.parseLong` on a regex-validated decimal:
/// overflow throws `NumberFormatException` upstream
/// (unchecked), ported as a panic (see module doc).
#[allow(
    clippy::expect_used,
    reason = "Java Long.parseLong throws NumberFormatException on overflow; port panics as documented"
)]
pub(super) fn parse_java_long(text: &str) -> i64 {
    text.parse::<i64>()
        .expect("Java Long.parseLong NumberFormatException (overflow)")
}

/// Java `Integer.parseInt` on a regex-validated decimal;
/// panics on overflow as documented in the module doc.
#[allow(
    clippy::expect_used,
    reason = "Java Integer.parseInt throws NumberFormatException on overflow; port panics as documented"
)]
pub(super) fn parse_java_int(text: &str) -> i32 {
    text.parse::<i32>()
        .expect("Java Integer.parseInt NumberFormatException (overflow)")
}
