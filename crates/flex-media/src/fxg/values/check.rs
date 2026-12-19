//! [`check`](super::check): one attribute value against its
//! Java-derived [`Kind`](super::Kind), with `DOMParserHelper` /
//! `TextHelper` throw texts (`FXGException_en.properties`).

use super::{Kind, NumKind};
use crate::fxg::validate::FxgError;

fn err(line: u32, col: u32, message: String) -> FxgError {
    FxgError::new(line, col, message)
}

fn invalid_double(line: u32, col: u32, name: &str, value: &str) -> FxgError {
    err(
        line,
        col,
        format!(
            "Attribute '{name}' contains invalid numeric value '{value}' - must be a double value."
        ),
    )
}

fn invalid_percent(line: u32, col: u32, name: &str, value: &str) -> FxgError {
    err(
        line,
        col,
        format!("Attribute '{name}' contains invalid percent value '{value}'."),
    )
}

/// Java `MessageFormat` rendering of a range bound: integral
/// values render grouped without decimals (`1,000`, `-255`),
/// matching the reference (`OutOfRangeValue`, bundle `:68`).
#[expect(
    clippy::float_cmp,
    clippy::cast_possible_truncation,
    reason = "range bounds are integral constants by construction"
)]
fn fmt_bound(v: f64) -> String {
    if v == v.trunc() && v.abs() < 1e16 {
        let n = v as i64;
        let digits = n.unsigned_abs().to_string();
        let mut out = String::new();
        for (i, c) in digits.chars().enumerate() {
            if i > 0 && (digits.len() - i).is_multiple_of(3) {
                out.push(',');
            }
            out.push(c);
        }
        if n < 0 { format!("-{out}") } else { out }
    } else {
        format!("{v}")
    }
}

fn out_of_range(line: u32, col: u32, name: &str, value: &str, min: f64, max: f64) -> FxgError {
    err(
        line,
        col,
        format!(
            "Attribute '{name}' contains invalid value '{value}' - must be greater than or equal to '{}' and less than or equal to '{}'.",
            fmt_bound(min),
            fmt_bound(max)
        ),
    )
}

/// Java `Double.parseDouble`: trims chars <= ' ', accepts an
/// `f`/`d` suffix; Rust's parser covers the decimal forms FXG
/// generators emit (hex-float accepted by Java is not ported).
fn parse_double(value: &str) -> Option<f64> {
    let t = value.trim_matches(|c: char| c <= ' ');
    if let Ok(v) = t.parse::<f64>() {
        return Some(v);
    }
    t.strip_suffix(['f', 'F', 'd', 'D'])?.parse::<f64>().ok()
}

fn parse_int(value: &str) -> Option<i64> {
    let v: i64 = value.parse().ok()?;
    i32::try_from(v).ok().map(|_| v)
}

fn is_color(value: &str) -> bool {
    let b = value.as_bytes();
    b.len() == 7 && b[0] == b'#' && b[1..].iter().all(u8::is_ascii_hexdigit)
}

fn check_color(name: &str, value: &str, line: u32, col: u32) -> Result<(), FxgError> {
    if is_color(value) {
        Ok(())
    } else {
        Err(err(
            line,
            col,
            format!(
                "Attribute '{name}' contains malformed color value '{value}' - must be of the form '#RRGGBB'."
            ),
        ))
    }
}

/// Ranged-double core shared by the ranged and percent forms.
/// `Ok(None)` is the newer-version default arm (warn in Java,
/// suppressed here).
fn ranged(
    name: &str,
    value: &str,
    min: f64,
    max: f64,
    greater: bool,
    line: u32,
    col: u32,
) -> Result<Option<f64>, FxgError> {
    let v = parse_double(value).ok_or_else(|| invalid_double(line, col, name, value))?;
    if (min..=max).contains(&v) {
        Ok(Some(v))
    } else if greater {
        Ok(None)
    } else {
        Err(out_of_range(line, col, name, value, min, max))
    }
}

fn num_percent(
    name: &str,
    value: &str,
    num_range: (f64, f64),
    pct_range: Option<(f64, f64)>,
    greater: bool,
    line: u32,
    col: u32,
) -> Result<(), FxgError> {
    if let Some(stripped) = value.strip_suffix('%') {
        let (min, max) = pct_range.unwrap_or(num_range);
        // Percent form: any parse/range failure becomes
        // InvalidPercentValue (parseNumberPercent catch arm),
        // except the greater-version range default.
        return match parse_double(stripped) {
            Some(v) if (min..=max).contains(&v) => Ok(()),
            Some(_) if greater => Ok(()),
            _ => Err(invalid_percent(line, col, name, value)),
        };
    }
    let (min, max) = num_range;
    ranged(name, value, min, max, greater, line, col)?;
    Ok(())
}

/// Whether a `Smart` numeric attempt succeeds (including the
/// greater-version range default), Java-helper style.
fn smart_numeric_ok(
    num: NumKind,
    name: &str,
    value: &str,
    greater: bool,
    line: u32,
    col: u32,
) -> bool {
    match num {
        NumKind::RangedDouble(min, max) => {
            ranged(name, value, min, max, greater, line, col).is_ok()
        }
        NumKind::RangedInt(min, max) => match parse_int(value) {
            Some(v) if (i64::from(min)..=i64::from(max)).contains(&v) => true,
            Some(_) => greater,
            None => false,
        },
        NumKind::NumPercent(min, max) => {
            num_percent(name, value, (min, max), None, greater, line, col).is_ok()
        }
        NumKind::Percent => check(Kind::Percent, name, value, line, col, greater, 2).is_ok(),
    }
}

/// Validate one attribute value against its Java-derived kind.
pub(crate) fn check(
    kind: Kind,
    name: &str,
    value: &str,
    line: u32,
    col: u32,
    greater: bool,
    major: u32,
) -> Result<(), FxgError> {
    match kind {
        Kind::Any => Ok(()),
        Kind::Double
        | Kind::Percent
        | Kind::Boolean
        | Kind::Color
        | Kind::Identifier
        | Kind::NonNegDouble => check_scalar(kind, name, value, line, col, greater, major),
        Kind::RangedDouble(..)
        | Kind::RangedInt(..)
        | Kind::NumPercent(..)
        | Kind::NumPercentSep(..) => check_ranged(kind, name, value, line, col, greater),
        Kind::Enum(..) | Kind::Blend | Kind::MaskType | Kind::ColorWithEnum => {
            check_enum(kind, name, value, line, col, greater, major)
        }
        Kind::TabStops => {
            if super::text::tab_stops_ok(value) {
                Ok(())
            } else {
                Err(err(line, col, format!("Malformed tab stops '{value}'.")))
            }
        }
        Kind::ColorMatrix => check_color_matrix(value, line, col),
        Kind::Smart(num, words, template) => {
            if smart_numeric_ok(num, name, value, greater, line, col) || words.contains(&value) {
                Ok(())
            } else {
                Err(err(line, col, template.replace("{value}", value)))
            }
        }
    }
}

fn check_scalar(
    kind: Kind,
    name: &str,
    value: &str,
    line: u32,
    col: u32,
    greater: bool,
    _major: u32,
) -> Result<(), FxgError> {
    match kind {
        Kind::Double => match parse_double(value) {
            Some(_) => Ok(()),
            None => Err(invalid_double(line, col, name, value)),
        },
        Kind::Percent => {
            if let Some(stripped) = value.strip_suffix('%') {
                match parse_double(stripped) {
                    Some(_) => Ok(()),
                    None => Err(invalid_percent(line, col, name, value)),
                }
            } else {
                check_scalar(Kind::Double, name, value, line, col, greater, 2)
            }
        }
        Kind::Boolean => {
            if value == "true" || value == "false" {
                Ok(())
            } else {
                Err(err(
                    line,
                    col,
                    format!(
                        "Attribute '{name}' contains invalid boolean value '{value}' - must be 'true' or 'false', case sensitive."
                    ),
                ))
            }
        }
        Kind::Color => check_color(name, value, line, col),
        Kind::Identifier => {
            let mut chars = value.chars();
            let ok = matches!(chars.next(), Some(c) if c.is_ascii_alphabetic() || c == '_')
                && chars.all(|c| c.is_ascii_alphanumeric() || c == '_');
            if ok || greater {
                Ok(())
            } else {
                Err(err(line, col, "Invalid identifier format.".to_string()))
            }
        }
        Kind::NonNegDouble => match parse_double(value) {
            None => Err(invalid_double(line, col, name, value)),
            Some(v) if v < 0.0 => Err(err(
                line,
                col,
                "RadiusX and RadiusY must be greater than 0.".to_string(),
            )),
            Some(_) => Ok(()),
        },
        _ => unreachable!("scalar kinds only"),
    }
}

fn check_ranged(
    kind: Kind,
    name: &str,
    value: &str,
    line: u32,
    col: u32,
    greater: bool,
) -> Result<(), FxgError> {
    match kind {
        Kind::RangedDouble(min, max) => {
            ranged(name, value, min, max, greater, line, col)?;
            Ok(())
        }
        Kind::RangedInt(min, max) => match parse_int(value) {
            None => Err(err(
                line,
                col,
                format!(
                    "Attribute '{name}' contains invalid numeric value '{value}' - must be an integer value."
                ),
            )),
            Some(v) if (i64::from(min)..=i64::from(max)).contains(&v) => Ok(()),
            Some(_) if greater => Ok(()),
            // Java parseInt ranged passes (value, min, max) to a
            // 4-slot template: the rendering shifts and leaves
            // a literal {3} (probed against the reference).
            Some(_) => Err(err(
                line,
                col,
                format!(
                    "Attribute '{value}' contains invalid value '{min}' - must be greater than or equal to '{max}' and less than or equal to '{{3}}'."
                ),
            )),
        },
        Kind::NumPercent(min, max) => {
            num_percent(name, value, (min, max), None, greater, line, col)
        }
        Kind::NumPercentSep(nmin, nmax, pmin, pmax) => num_percent(
            name,
            value,
            (nmin, nmax),
            Some((pmin, pmax)),
            greater,
            line,
            col,
        ),
        _ => unreachable!("ranged kinds only"),
    }
}

fn check_enum(
    kind: Kind,
    name: &str,
    value: &str,
    line: u32,
    col: u32,
    greater: bool,
    major: u32,
) -> Result<(), FxgError> {
    match kind {
        Kind::Enum(values, template, greater_ok) => {
            if values.contains(&value) || (greater && greater_ok) {
                Ok(())
            } else {
                Err(err(line, col, template.replace("{value}", value)))
            }
        }
        Kind::Blend => {
            // Tier 1 (incl. auto) always passes; tier 2 passes
            // outside FXG 1.0; unknown passes only on the
            // greater-version warn arm outside 1.0.
            let tier = super::blend_class(value);
            if tier == 1 || (tier == 2 && major != 1) || (tier == 0 && greater && major != 1) {
                Ok(())
            } else {
                Err(err(line, col, format!("Unknown blend mode '{value}'.")))
            }
        }
        Kind::MaskType => {
            let ok = value == "clip"
                || value == "alpha"
                || ((value == "luminosity" || greater) && major != 1);
            if ok {
                Ok(())
            } else {
                Err(err(line, col, format!("Unknown maskType '{value}'.")))
            }
        }
        Kind::ColorWithEnum => {
            if value == "transparent" || value == "inherit" {
                Ok(())
            } else {
                check_color(name, value, line, col)
            }
        }
        _ => unreachable!("enum kinds only"),
    }
}

fn check_color_matrix(value: &str, line: u32, col: u32) -> Result<(), FxgError> {
    // StringTokenizer over ',': empty tokens skipped, at most
    // 20 parsed (get4x5FloatMatrix).
    let mut count = 0;
    for token in value.split(',') {
        if token.is_empty() || count >= 20 {
            continue;
        }
        count += 1;
        if parse_double(token).is_none() {
            return Err(err(
                line,
                col,
                format!(
                    "Invalid color matrix value '{value}' - must be a comma delimited String of 20 numbers."
                ),
            ));
        }
    }
    Ok(())
}
