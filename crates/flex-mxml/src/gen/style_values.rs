//! `fx:Style` declaration conversion (`Descriptor.getLexicalUnitAsString`
//! parity for inline style blocks).

use super::values::{escape_as3_string, value_expr};

/// `background-color` → `backgroundColor` (`CssCompiler` dehyphenizes
/// property names before `StyleDef.vm` prints them).
pub(crate) fn dehyphenize(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut upper = false;
    for ch in name.chars() {
        if upper {
            out.extend(ch.to_uppercase());
            upper = false;
        } else if ch == '-' {
            upper = true;
        } else {
            out.push(ch);
        }
    }
    out
}

/// CSS declaration value → AS3 rvalue, mirroring
/// `flash.css.Descriptor.getLexicalUnitAsString` by lexical type:
/// `#rrggbb` → lowercase `0x…` (Java `Character.forDigit`), named colors
/// → uppercase-table `0x…`, dimensions → px ints, times → frame ints,
/// comma lists → `[a, b]`, idents → quoted strings. Anything else keeps
/// the bare-or-quoted attribute rule.
pub(crate) fn style_value_expr(value: &str) -> String {
    let v = value.trim();
    if let Some(hex) = v.strip_prefix('#')
        && !hex.is_empty()
        && hex.chars().all(|c| c.is_ascii_hexdigit())
    {
        let expanded: String = match hex.len() {
            3 => hex.chars().flat_map(|c| [c, c]).collect(),
            _ => hex.to_string(),
        };
        return format!("0x{}", expanded.to_ascii_lowercase());
    }
    if let Some(expr) = class_reference_expr(v) {
        return expr;
    }
    if let Some(items) = split_value_list(v) {
        let inner: Vec<String> = items.iter().map(|item| style_value_expr(item)).collect();
        return format!("[{}]", inner.join(", "));
    }
    style_token_expr(v)
}

/// `ClassReference(path)` → bare class path (`null` for empty/null args),
/// as `StyleDef.vm` prints it.
fn class_reference_expr(v: &str) -> Option<String> {
    let inner = v
        .strip_prefix("ClassReference(")
        .and_then(|rest| rest.strip_suffix(')'))?;
    let path = inner.trim().trim_matches('"').trim_matches('\'');
    if path.is_empty() || path == "null" {
        Some("null".to_string())
    } else {
        Some(path.to_string())
    }
}

/// Top-level comma split (outside parens/quotes); `None` for single values.
fn split_value_list(v: &str) -> Option<Vec<&str>> {
    if !v.contains(',') {
        return None;
    }
    let mut items = Vec::new();
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    let mut start = 0;
    for (i, ch) in v.char_indices() {
        match quote {
            Some(q) if ch == q => quote = None,
            None if ch == '"' || ch == '\'' => quote = Some(ch),
            None if ch == '(' => depth += 1,
            None if ch == ')' => depth -= 1,
            None if ch == ',' && depth == 0 => {
                items.push(v[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
    }
    if items.is_empty() || quote.is_some() || depth != 0 {
        return None;
    }
    items.push(v[start..].trim());
    Some(items)
}

/// One non-list declaration token → AS3 rvalue (lexical-type driven).
fn style_token_expr(v: &str) -> String {
    if let Some(color) = descriptor_named_color(v) {
        return color.to_string();
    }
    if let Some(expr) = dimension_expr(v) {
        return expr;
    }
    if (v.starts_with('"') && v.ends_with('"') && v.len() >= 2)
        || (v.starts_with('\'') && v.ends_with('\'') && v.len() >= 2)
    {
        let inner = &v[1..v.len() - 1];
        return format!("\"{}\"", inner.replace('"', "'"));
    }
    if v.eq_ignore_ascii_case("true") || v.eq_ignore_ascii_case("false") {
        return v.to_string();
    }
    if is_bare_number(v) {
        return real_expr(v);
    }
    if is_ident_token(v) {
        return format!("\"{}\"", escape_as3_string(v));
    }
    value_expr(v)
}

/// `Descriptor.convertColorName` table (uppercase hex, incl. `halo*`).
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

/// `Descriptor.convertColorName` lookup.
fn descriptor_named_color(v: &str) -> Option<&'static str> {
    let lower = v.to_ascii_lowercase();

    NAMED_COLORS
        .binary_search_by_key(&lower.as_str(), |(known, _)| *known)
        .ok()
        .map(|index| NAMED_COLORS[index].1)
}

/// `<number><unit>` → px int (`getLengthAsString`) or frame int
/// (`getTimeAsString`: ms as-is, s ×60). Percentages stay strings.
#[allow(
    clippy::cast_possible_truncation,
    reason = "CSS dimension literals are human-scale; Java intValue truncates the same way"
)]
fn dimension_expr(v: &str) -> Option<String> {
    let split = v.find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-' || c == '+'))?;
    let (num, unit) = v.split_at(split);
    if num.is_empty() || num == "-" || num == "+" || num == "." {
        return None;
    }
    let value: f32 = num.parse().ok()?;
    let factor = match unit.to_ascii_lowercase().as_str() {
        "px" | "pt" | "ms" => 1.0,
        "pc" => 12.0,
        "in" => 72.0,
        "cm" => 72.0 / 2.54,
        "mm" => 72.0 / 10.0 / 2.54,
        "s" => 60.0,
        _ => return None,
    };
    Some(format!("{}", (value * factor) as i32))
}

fn is_bare_number(v: &str) -> bool {
    let t = v.strip_prefix('-').unwrap_or(v);
    !t.is_empty()
        && t.bytes().all(|b| b.is_ascii_digit() || b == b'.')
        && t.bytes().filter(|b| *b == b'.').count() <= 1
        && t.bytes().any(|b| b.is_ascii_digit())
}

/// Java `Float.toString` shape for `SAC_REAL` (integral floats keep `.0`).
fn real_expr(v: &str) -> String {
    if !v.contains('.') {
        return v.to_string();
    }
    match v.parse::<f32>() {
        Ok(f) if f.fract() == 0.0 && f.abs() < 1.0e7 => format!("{f:.1}"),
        Ok(f) => {
            let s = f.to_string();
            if s.contains('.') || s.contains('e') {
                s
            } else {
                format!("{s}.0")
            }
        }
        Err(_) => v.to_string(),
    }
}

fn is_ident_token(v: &str) -> bool {
    !v.is_empty()
        && v.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
}
