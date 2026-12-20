//! Declaration-value normalization, ported from `flash.css.Descriptor`.
//!
//! Covers `getColorAsString` (16 named colors + `halo*` extras),
//! `getLengthAsString` (absolute units + size keywords), `getTimeAsString`
//! (kept for parity), `getListAsString`, and
//! `getLexicalUnitAsString` (ident quoting, `Embed`/`ClassReference`/
//! `PropertyReference` functions, `url()`).

use crate::model::{CssValue, FlexError};

/// Functions Flex understands inside values (plus `local()` for `@font-face`
/// `src:` and `url()`). Anything else → `FunctionNotSupported`.
const KNOWN_FUNCTIONS: &[&str] = &[
    "Embed",
    "ClassReference",
    "PropertyReference",
    "local",
    "url",
    "rgb",
    "rgba",
];

/// `Descriptor.convertColorName`, incl. the non-standard `halo*`/`magenta`/
/// `cyan` extras shared with `mx.styles.StyleManager.colorNames`.
#[must_use]
pub fn named_color(name: &str) -> Option<&'static str> {
    // Sorted lookup table (was a `match` on the first letter, like the Java
    // switch; the table keeps cognitive complexity flat as names grow).
    const NAMED_COLORS: &[(&str, &str)] = &[
        ("aqua", "0x00FFFF"),
        ("black", "0x000000"),
        ("blue", "0x0000FF"),
        ("cyan", "0x00FFFF"),
        ("fuchsia", "0xFF00FF"),
        ("gray", "0x808080"),
        ("green", "0x008000"),
        ("haloblue", "0x009DFF"),
        ("halogreen", "0x80FF4D"),
        ("haloorange", "0xFFB600"),
        ("halosilver", "0xAECAD9"),
        ("lime", "0x00FF00"),
        ("magenta", "0xFF00FF"),
        ("maroon", "0x800000"),
        ("navy", "0x000080"),
        ("olive", "0x808000"),
        ("purple", "0x800080"),
        ("red", "0xFF0000"),
        ("silver", "0xC0C0C0"),
        ("teal", "0x008080"),
        ("white", "0xFFFFFF"),
        ("yellow", "0xFFFF00"),
    ];
    let lower = name.to_ascii_lowercase();
    NAMED_COLORS
        .binary_search_by_key(&lower.as_str(), |(known, _)| *known)
        .ok()
        .map(|index| NAMED_COLORS[index].1)
}

/// Absolute font-size keywords → px (`getLengthAsString` SAC_IDENT branch).
#[must_use]
pub fn absolute_size(name: &str) -> Option<i32> {
    match name.to_ascii_lowercase().as_str() {
        "xx-small" => Some(7),
        "x-small" => Some(8),
        "small" => Some(10),
        "medium" => Some(12),
        "large" => Some(14),
        "x-large" => Some(17),
        "xx-large" => Some(21),
        _ => None,
    }
}

/// `#rgb` / `#rrggbb` → `0xRRGGBB`. (Batik handed Java an `RGBCOLOR`
/// lexical unit here; cssparser hands us the raw hash.)
#[must_use]
pub fn hash_to_color(hash: &str) -> Option<String> {
    let hex = |c: u8| (c as char).is_ascii_hexdigit();
    match hash.len() {
        3 if hash.bytes().all(hex) => {
            let e: String = hash.chars().flat_map(|c| [c, c]).collect();
            Some(format!("0x{}", e.to_ascii_uppercase()))
        }
        6 if hash.bytes().all(hex) => Some(format!("0x{}", hash.to_ascii_uppercase())),
        _ => None,
    }
}

/// `rgb(r, g, b)` with int or `%` components → `0xRRGGBB`.
#[must_use]
pub fn rgb_function(args: &[String]) -> Option<String> {
    use std::fmt::Write as _;
    if args.len() != 3 {
        return None;
    }
    let mut out = String::from("0x");
    for arg in args {
        let a = arg.trim();
        let digit: u32 = if let Some(pct) = a.strip_suffix('%') {
            let scaled = pct.trim().parse::<f32>().ok()? * 255.0 / 100.0;
            digit_from_float(scaled)?
        } else {
            a.parse::<u32>().ok()?
        };
        if digit > 255 {
            return None;
        }
        let _ = write!(out, "{digit:02X}");
    }
    Some(out)
}

/// `i32` bounds as `f32` literals (both are exact, so no cast is involved).
const I32_MIN_F32: f32 = -2_147_483_648.0;
const I32_MAX_F32: f32 = 2_147_483_648.0;

/// A float that must land on a `u32` (an `rgb()` `%` component): finite,
/// non-negative, and in range — anything else is `ValueNotSupported`,
/// never a saturating cast.
fn digit_from_float(value: f32) -> Option<u32> {
    if !value.is_finite() || value < 0.0 || value > 255.0 {
        return None;
    }
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "checked finite and within 0.0..=255.0 just above"
    )]
    Some(value.round() as u32)
}

/// A float that must land on an `i32` (a px length or frame count): finite
/// and in range — anything else is `ValueNotSupported`, never a
/// saturating cast.
fn int_from_float(value: f32) -> Option<i32> {
    if !value.is_finite() {
        return None;
    }
    let rounded = value.round();
    if (I32_MIN_F32..=I32_MAX_F32).contains(&rounded) {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "checked finite and within i32 range just above"
        )]
        Some(rounded as i32)
    } else {
        None
    }
}

/// Convert one dimension to px (`getLengthAsString`).
#[must_use]
pub fn length_to_px(value: f32, unit: &str) -> Option<i32> {
    let px = match unit.to_ascii_lowercase().as_str() {
        "px" | "pt" => value,
        "pc" => value * 12.0,
        "in" => value * 72.0,
        "cm" => value * 72.0 / 2.54,
        "mm" => value * 72.0 / 10.0 / 2.54,
        _ => return None,
    };
    int_from_float(px)
}

/// Convert one time value to an integer (`getTimeAsString`):
/// milliseconds stay, seconds scale by 60 (frames, mirroring the Java math).
#[must_use]
pub fn time_to_int(value: f32, unit: &str) -> Option<i32> {
    match unit.to_ascii_lowercase().as_str() {
        "ms" => int_from_float(value),
        "s" => int_from_float(value * 60.0),
        _ => None,
    }
}

/// Normalize one bare identifier the way `getLexicalUnitAsString` does:
/// color → `0x…`, size keyword → px int, `true`/`false` bare, else quoted.
pub fn ident_value(_name: &str, ident: &str) -> Result<CssValue, FlexError> {
    if let Some(color) = named_color(ident) {
        return Ok(CssValue::Color(color.to_string()));
    }
    if let Some(px) = absolute_size(ident) {
        return Ok(CssValue::Length(px.to_string()));
    }
    if ident.eq_ignore_ascii_case("true") {
        return Ok(CssValue::Bool(true));
    }
    if ident.eq_ignore_ascii_case("false") {
        return Ok(CssValue::Bool(false));
    }
    Ok(CssValue::IdentQuoted(format!(
        "\"{}\"",
        ident.replace('"', "'")
    )))
}

/// Normalize a function call. `rgb()` folds to a color; the rest keep
/// `Name(arg, arg)` shape (`getListAsString` with `quoteIdentifier=false`).
pub fn function_value(_prop: &str, name: &str, args: Vec<String>) -> Result<CssValue, FlexError> {
    if !KNOWN_FUNCTIONS.iter().any(|k| k.eq_ignore_ascii_case(name)) {
        return Err(FlexError::FunctionNotSupported(name.to_string()));
    }
    if name.eq_ignore_ascii_case("rgb") || name.eq_ignore_ascii_case("rgba") {
        if let Some(color) = rgb_function(&args) {
            return Ok(CssValue::Color(color));
        }
        return Err(FlexError::ValueNotSupported(format!(
            "{name}({})",
            args.join(", ")
        )));
    }
    if name.eq_ignore_ascii_case("url") && args.len() == 1 {
        return Ok(CssValue::Url(format!("\"{}\"", args[0].replace('"', "'"))));
    }
    Ok(CssValue::Function {
        name: name.to_string(),
        args,
    })
}

/// Quote a string token, matching Java's `'"' + s.replace('"', '\'') + '"'`.
#[must_use]
pub fn quote_string(s: &str) -> String {
    format!("\"{}\"", s.replace('"', "'"))
}

/// One surrounding pair of double quotes, when present (the stored
/// [`CssValue::Quoted`]/[`CssValue::IdentQuoted`] shape carries them).
fn strip_outer_quotes(s: &str) -> &str {
    let bytes = s.as_bytes();
    if bytes.len() >= 2 && bytes[0] == b'"' && bytes[bytes.len() - 1] == b'"' {
        &s[1..s.len() - 1]
    } else {
        s
    }
}

/// `Descriptor.getIdentAsString` (`Descriptor.java:212-249`) over a
/// normalized [`CssValue`]: idents/strings/uris append their raw
/// content, list separators append a bare comma, integers append,
/// booleans append their ident text, and every other unit (reals,
/// lengths, compiled colors, functions) appends nothing — Java's
/// `getStringValue` throws `IllegalStateException` there and the
/// catch logs `UnparsableCSS` (`Descriptor.java:237-243`).
#[must_use]
pub fn ident_as_string(value: &CssValue) -> String {
    match value {
        CssValue::List(items) => items
            .iter()
            .map(ident_as_string)
            .collect::<Vec<_>>()
            .join(","),
        CssValue::Quoted(s) | CssValue::IdentQuoted(s) | CssValue::Url(s) => {
            strip_outer_quotes(s).to_string()
        }
        CssValue::Number(s) if !s.contains(['.', 'e', 'E']) => s.clone(),
        CssValue::Bool(b) => b.to_string(),
        CssValue::Number(_)
        | CssValue::Length(_)
        | CssValue::Color(_)
        | CssValue::Function { .. } => String::new(),
    }
}

/// `Descriptor.getIdentAsString` (`Descriptor.java:212-249`) over the
/// raw token stream `decls` collects for one declaration value:
/// `SAC_IDENT`/`SAC_STRING_VALUE`/`SAC_URI` append their string,
/// `SAC_INTEGER` appends, `SAC_OPERATOR_COMMA` appends a bare comma,
/// and every other unit (reals, dimensions, percentages, hashes,
/// non-`url` functions, operators) appends nothing, mirroring the
/// `IllegalStateException` catch at `Descriptor.java:237-243`.
pub(crate) fn ident_chain(tokens: &[crate::decls::Raw]) -> String {
    use crate::decls::Raw;
    let mut text = String::new();
    for token in tokens {
        match token {
            Raw::Ident(name) | Raw::Str(name) => text.push_str(name),
            Raw::Num(number) if !number.contains(['.', 'e', 'E']) => text.push_str(number),
            Raw::Comma => text.push(','),
            Raw::Url(url) => text.push_str(url),
            // `url("…")` arrives as a function; Batik hands Java one
            // `SAC_URI` unit whose string value is the address.
            Raw::Func(name, args) if name.eq_ignore_ascii_case("url") => {
                if let Some(Raw::Str(content) | Raw::Ident(content)) = args.first() {
                    text.push_str(content);
                }
            }
            _ => {}
        }
    }
    text
}
