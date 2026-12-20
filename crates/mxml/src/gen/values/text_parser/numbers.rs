//! The numeric arm of `TextParser.parseValue`
//! (`TextParser.java:400-427,611-719,839-843`): `Integer.decode` /
//! `Long.decode` / `Double.valueOf` emulation with the
//! leading-zero octal rejection, plus the percentage pattern.
use super::ParsedValue;
use super::strings::control_trim;

/// `TextParser.hasLeadingZeros` (`TextParser.java:611-621`): a
/// leading `0` that `Integer.decode` would read as octal rejects —
/// except `0x`/`0X` hex and `0.` decimals. Only the first char is
/// inspected, so `-021` and `+021` escape the check (and decode as
/// octal).
fn has_leading_zeros(s: &str) -> bool {
    s.len() > 1
        && s.starts_with('0')
        && !s.starts_with("0x")
        && !s.starts_with("0X")
        && !s.starts_with("0.")
}

/// `Descriptor.convertColorName` (`Descriptor.java:57-191`): the
/// sixteen HTML colors plus the `magenta`/`cyan`/`halo*` extras,
/// returned in `0xRRGGBB` form.
fn convert_color_name(s: &str) -> Option<&'static str> {
    const COLORS: &[(&str, &str)] = &[
        ("black", "0x000000"),
        ("blue", "0x0000FF"),
        ("green", "0x008000"),
        ("gray", "0x808080"),
        ("silver", "0xC0C0C0"),
        ("lime", "0x00FF00"),
        ("olive", "0x808000"),
        ("white", "0xFFFFFF"),
        ("yellow", "0xFFFF00"),
        ("maroon", "0x800000"),
        ("magenta", "0xFF00FF"),
        ("navy", "0x000080"),
        ("red", "0xFF0000"),
        ("purple", "0x800080"),
        ("teal", "0x008080"),
        ("fuchsia", "0xFF00FF"),
        ("aqua", "0x00FFFF"),
        ("cyan", "0x00FFFF"),
        ("haloGreen", "0x80FF4D"),
        ("haloBlue", "0x009DFF"),
        ("haloOrange", "0xFFB600"),
        ("haloSilver", "0xAECAD9"),
    ];
    COLORS
        .iter()
        .find(|(name, _)| s.eq_ignore_ascii_case(name))
        .map(|(_, hex)| *hex)
}

/// `Integer.decode` / `Long.decode` (`java.lang.Integer:647`,
/// `java.lang.Long:935`): optional sign, then `0x`/`0X`/`#` hex, a
/// leading-`0` octal, or decimal. `None` on malformed input or
/// overflow of the target range.
fn decode_radix(s: &str, long: bool) -> Option<i64> {
    let (neg, rest) = match s.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, s.strip_prefix('+').unwrap_or(s)),
    };
    if rest.is_empty() {
        return None;
    }
    let (digits, radix) =
        if let Some(hex) = rest.strip_prefix("0x").or_else(|| rest.strip_prefix("0X")) {
            (hex, 16)
        } else if let Some(hex) = rest.strip_prefix('#') {
            (hex, 16)
        } else if rest.len() > 1 && rest.starts_with('0') {
            (&rest[1..], 8)
        } else {
            (rest, 10)
        };
    if digits.is_empty() {
        return None;
    }
    let mut magnitude: u64 = 0;
    for c in digits.chars() {
        let digit = u64::from(c.to_digit(radix)?);
        magnitude = magnitude
            .checked_mul(u64::from(radix))?
            .checked_add(digit)?;
    }
    let limit: u64 = if long {
        if neg {
            (i64::MAX as u64) + 1
        } else {
            i64::MAX as u64
        }
    } else if neg {
        2_147_483_648
    } else {
        i32::MAX as u64
    };
    if magnitude > limit {
        return None;
    }
    Some(if neg {
        if magnitude == (i64::MAX as u64) + 1 {
            i64::MIN
        } else {
            -magnitude.cast_signed()
        }
    } else {
        magnitude.cast_signed()
    })
}

/// `TextParser.parseInt` (`TextParser.java:626-654`).
pub(crate) fn parse_int(s: &str, convert_color: bool) -> Option<i32> {
    let converted;
    let s = if convert_color && let Some(hex) = convert_color_name(s) {
        converted = hex;
        converted
    } else {
        s
    };
    if has_leading_zeros(s) {
        return None;
    }
    decode_radix(s, false)
        .map(|n| i32::try_from(n).unwrap_or(if n < 0 { i32::MIN } else { i32::MAX }))
}

/// `TextParser.parseUInt` (`TextParser.java:659-689`).
pub(crate) fn parse_uint(s: &str, convert_color: bool) -> Option<u32> {
    let converted;
    let s = if convert_color && let Some(hex) = convert_color_name(s) {
        converted = hex;
        converted
    } else {
        s
    };
    if has_leading_zeros(s) {
        return None;
    }
    let value = decode_radix(s, true)?;
    u32::try_from(value).ok()
}

/// `Double.valueOf` (`java.lang.Double`): `NaN`, `Infinity`, decimal
/// and hex-float literals with an optional `[fFdD]` suffix, after
/// `String.trim`.
fn java_double_value(s: &str) -> Option<f64> {
    let t = control_trim(s);
    if t.is_empty() {
        return None;
    }
    let (neg, rest) = match t.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, t.strip_prefix('+').unwrap_or(t)),
    };
    match rest {
        "NaN" => return Some(f64::NAN),
        "Infinity" => {
            return Some(if neg {
                f64::NEG_INFINITY
            } else {
                f64::INFINITY
            });
        }
        _ => {}
    }
    if let Some(hex) = rest.strip_prefix("0x").or_else(|| rest.strip_prefix("0X")) {
        return parse_hex_float(hex, neg);
    }
    parse_decimal_float(t)
}

/// Decimal arm of `Double.valueOf`: `[sign] digits [. digits]
/// [exp] [fFdD]`, `.` requiring digits on one side, the Rust parser
/// doing the value conversion (overflow reads as infinity, as in
/// Java).
fn parse_decimal_float(t: &str) -> Option<f64> {
    let (neg, rest) = match t.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, t.strip_prefix('+').unwrap_or(t)),
    };
    let body = match rest.chars().last() {
        Some('f' | 'F' | 'd' | 'D') if !rest.is_empty() => &rest[..rest.len() - 1],
        _ => rest,
    };
    let chars: Vec<char> = body.chars().collect();
    let mut i = 0usize;
    let mut digits = 0usize;
    while i < chars.len() && chars[i].is_ascii_digit() {
        i += 1;
        digits += 1;
    }
    if i < chars.len() && chars[i] == '.' {
        i += 1;
        while i < chars.len() && chars[i].is_ascii_digit() {
            i += 1;
            digits += 1;
        }
    }
    if digits == 0 {
        return None;
    }
    if i < chars.len() && (chars[i] == 'e' || chars[i] == 'E') {
        i += 1;
        if i < chars.len() && (chars[i] == '+' || chars[i] == '-') {
            i += 1;
        }
        let mut exp_digits = 0usize;
        while i < chars.len() && chars[i].is_ascii_digit() {
            i += 1;
            exp_digits += 1;
        }
        if exp_digits == 0 {
            return None;
        }
    }
    if i != chars.len() {
        return None;
    }
    let value: f64 = body.parse().ok()?;
    Some(if neg { -value } else { value })
}

/// Hex-float arm of `Double.valueOf`: the binary exponent `p` is
/// required (`0x1.8p3`).
fn parse_hex_float(hex: &str, neg: bool) -> Option<f64> {
    let body = match hex.chars().last() {
        Some('f' | 'F' | 'd' | 'D') if hex.len() > 1 => &hex[..hex.len() - 1],
        _ => hex,
    };
    let (mantissa, exp_part) = body.split_once(['p', 'P'])?;
    let (int_part, frac_part) = match mantissa.split_once('.') {
        Some((a, b)) => (a, b),
        None => (mantissa, ""),
    };
    if int_part.is_empty() && frac_part.is_empty() {
        return None;
    }
    let mut value = 0.0f64;
    for c in int_part.chars() {
        value = value * 16.0 + f64::from(c.to_digit(16)?);
    }
    let mut scale = 1.0f64 / 16.0;
    for c in frac_part.chars() {
        value += f64::from(c.to_digit(16)?) * scale;
        scale /= 16.0;
    }
    let exp: i32 = exp_part.parse().ok()?;
    let value = value * 2f64.powi(exp);
    Some(if neg { -value } else { value })
}

/// `TextParser.parseNumber` (`TextParser.java:694-719`): an
/// `Integer` when `parseInt` succeeds, else a `Double`.
pub(crate) fn parse_number(s: &str, convert_color: bool) -> Option<ParsedValue> {
    if has_leading_zeros(s) {
        return None;
    }
    if let Some(n) = parse_int(s, convert_color) {
        return Some(ParsedValue::Int(n));
    }
    java_double_value(s).map(ParsedValue::Double)
}

/// `TextParser.parsePercentage` (`TextParser.java:839-843`) over the
/// pattern `\s*((\d+)(.(\d)+)?)\s*%\s*` (`TextParser.java:46`, `.`
/// unescaped): returns the canonicalized `Double` the
/// `percentage()` callback builds (`AbstractBuilder.java:238-242`).
pub(crate) fn parse_percentage(text: &str) -> Option<f64> {
    let chars: Vec<char> = text.chars().collect();
    let is_space = |c: char| matches!(c, ' ' | '\t' | '\n' | '\x0B' | '\x0C' | '\r');
    let is_digit = |c: char| c.is_ascii_digit();
    let is_line_term = |c: char| matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}');
    let skip_spaces = |mut i: usize| {
        while i < chars.len() && is_space(chars[i]) {
            i += 1;
        }
        i
    };
    let tail_ok = |mut i: usize| {
        i = skip_spaces(i);
        if i >= chars.len() || chars[i] != '%' {
            return false;
        }
        skip_spaces(i + 1) == chars.len()
    };
    let start = skip_spaces(0);
    let mut first_run_end = start;
    while first_run_end < chars.len() && is_digit(chars[first_run_end]) {
        first_run_end += 1;
    }
    if first_run_end == start {
        return None;
    }
    // Greedy-first search over the optional `.(digits)` group,
    // mirroring regex backtracking order.
    let mut first_end = first_run_end;
    loop {
        if first_end > start {
            let after_any = first_end + 1;
            if after_any <= chars.len()
                && first_end < chars.len()
                && !is_line_term(chars[first_end])
            {
                let mut second_end = after_any;
                while second_end < chars.len() && is_digit(chars[second_end]) {
                    second_end += 1;
                }
                let mut second = second_end;
                while second > after_any {
                    if tail_ok(second) {
                        return percentage_value(&chars[start..second]);
                    }
                    second -= 1;
                }
            }
            if tail_ok(first_end) {
                return percentage_value(&chars[start..first_end]);
            }
        }
        if first_end == start + 1 {
            break;
        }
        first_end -= 1;
    }
    None
}

fn percentage_value(group: &[char]) -> Option<f64> {
    let text: String = group.iter().collect();
    // `Double.valueOf` on the group (the any-char may make it
    // throw in Java; `1x5%` has no such corpus case). A group the
    // regex accepted but `Double.valueOf` rejects reads as an
    // invalid percentage at the call site.
    java_double_value(&text)
}

/// Java `Double.toString` (`java.lang.Double`) on the shortest
/// round-trip digits (Rust's `{:e}` formatting agrees digit-for-digit
/// on the shortest representation): plain decimal for
/// `10^-3 <= |x| < 10^7`, scientific `d.dddE<exp>` otherwise.
pub(crate) fn java_double_to_string(value: f64) -> String {
    if value.is_nan() {
        return "NaN".to_string();
    }
    if value.is_infinite() {
        return if value < 0.0 {
            "-Infinity".to_string()
        } else {
            "Infinity".to_string()
        };
    }
    if value == 0.0 {
        return if value.is_sign_negative() {
            "-0.0".to_string()
        } else {
            "0.0".to_string()
        };
    }
    let rendered = format!("{:e}", value.abs());
    let (mantissa, exp) = rendered.split_once('e').unwrap_or((&rendered, "0"));
    let digits: String = mantissa.chars().filter(|c| *c != '.').collect();
    let exp: i32 = exp.parse().unwrap_or(0);
    let sign = if value < 0.0 { "-" } else { "" };
    if (-3..7).contains(&exp) {
        let point = usize::try_from(exp + 1).unwrap_or(0);
        let body = if exp < 0 {
            format!(
                "0.{}{}",
                "0".repeat(usize::try_from(-exp - 1).unwrap_or(0)),
                digits
            )
        } else if point >= digits.len() {
            format!("{}{}.0", digits, "0".repeat(point - digits.len()))
        } else {
            format!("{}.{}", &digits[..point], &digits[point..])
        };
        format!("{sign}{body}")
    } else {
        let frac = if digits.len() > 1 { &digits[1..] } else { "0" };
        format!("{sign}{}.{}E{exp}", &digits[..1], frac)
    }
}
