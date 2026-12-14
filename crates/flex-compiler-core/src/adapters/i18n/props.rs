//! `.properties` parsing for the `I18nAdapter`.
//!
//! Port of `OrderedProperties.load2`/`loadProperty`/`unescape`
//! (`flex2/compiler/util/OrderedProperties.java:322-642`) plus
//! `PropertyText.load` value classification
//! (`flex2/compiler/i18n/PropertyText.java:97-254`): BOM skip on line 1,
//! blank/`#`/`!` comment lines, `\` continuations (any trailing
//! backslash on a line longer than 1 joins the next physical line with
//! leading whitespace stripped), key terminators `=: \t` (only `=` in
//! flex2 mode), separator run skipping, values ending at `\f`,
//! `\uXXXX`/`\t`/`\n`/`\r`/`\f` unescaping with per-bad-digit
//! `MalformedEncoding` logging, bare keys dropped (the separator probe
//! throws `StringIndexOutOfBounds` in Java and `loadProperty` returns
//! null), and duplicate keys keeping first-seen order with the last
//! value/line (`OrderedProperties.put` + `lines` map).

/// One classified `.properties` value (`PropertyText.load`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PropValue {
    /// Plain string value.
    Text(String),
    /// `ClassReference("name")` / `ClassReference(null)` parameter.
    ClassRef(Option<String>),
    /// `Embed(...)` directive, verbatim (validated by the adapter).
    Embed(String),
}

/// One entry: first-seen key order, last value wins, last line wins.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PropEntry {
    pub key: String,
    pub value: PropValue,
    /// Post-unescape raw string before classification.
    pub raw: String,
    /// 1-based line of the last occurrence (`lines` map).
    pub line: u32,
}

/// A diagnostic collected while parsing (Java `ThreadLocalToolkit.log`
/// sites in `OrderedProperties`/`PropertyText`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PropDiag {
    /// `OrderedProperties.MalformedEncoding`: one per bad `\u` digit,
    /// carrying the whole string passed to `unescape`.
    MalformedEncoding(String),
    /// `StringIndexOutOfBoundsException` from `unescape` (truncated
    /// `\uXXXX` or trailing `\`): message `Index {len} out of bounds
    /// for length {len}` (UTF-16 length, like Java).
    TruncatedUnescape(usize),
    /// `PropertyText.InvalidClassReference` at an entry line.
    InvalidClassReference(u32),
    /// `OrderedProperties.RemovedFromProperty` warning (flex2 mode).
    RemovedFromProperty(String, String),
}

/// Parse result: entries in key order plus diagnostics in Java log
/// order (unescape diagnostics from the load pass first, then
/// `PropertyText` classification diagnostics).
#[derive(Debug, Clone, Default)]
pub struct ParsedProperties {
    pub entries: Vec<PropEntry>,
    pub diags: Vec<PropDiag>,
}

const CLASS_REFERENCE: &str = "ClassReference(";
const EMBED: &str = "Embed(";

/// Parse `.properties` text into typed entries (`PropertyText.load`).
#[must_use]
pub fn parse_properties_detailed(text: &str, flex2_compatible: bool) -> ParsedProperties {
    let mut out = ParsedProperties::default();
    let physical = physical_lines(text);
    // Raw entries in first-seen order: (key, raw value, line).
    let mut raw_entries: Vec<(String, String, u32)> = Vec::new();
    let mut idx = 0usize;
    let mut line_number: u32 = 0;
    while idx < physical.len() {
        let mut line = physical[idx].clone();
        idx += 1;
        line_number += 1;
        if line_number == 1 && line.starts_with('\u{FEFF}') {
            line.remove(0);
        }
        let start = first_non_ws(&line);
        if line.trim_matches(|c: char| c <= ' ').is_empty() {
            continue;
        }
        if matches!(line[start..].chars().next(), Some('#' | '!')) {
            continue;
        }
        let mut logical: String = line[start..].to_string();
        let mut current = line;
        // Continuation: `line.length() > 1 && line.charAt(len-1) == '\\'`
        // on the latest physical line (`OrderedProperties.java:378`).
        while current.chars().count() > 1 && current.ends_with('\\') {
            logical.pop();
            if idx >= physical.len() {
                break;
            }
            current = physical[idx].clone();
            idx += 1;
            line_number += 1;
            let ns = first_non_ws(&current);
            logical.push_str(&current[ns..]);
        }
        match load_property(&logical, flex2_compatible, &mut out.diags) {
            LoadOutcome::Entry(key, value) => {
                if let Some(slot) = raw_entries
                    .iter_mut()
                    .find(|(known, _, _)| known == &key)
                {
                    slot.1 = value;
                    slot.2 = line_number;
                } else {
                    raw_entries.push((key, value, line_number));
                }
            }
            LoadOutcome::Dropped => {}
            LoadOutcome::Truncated => break,
        }
        if out
            .diags
            .iter()
            .any(|d| matches!(d, PropDiag::TruncatedUnescape(_)))
        {
            break;
        }
    }
    if out
        .diags
        .iter()
        .any(|d| matches!(d, PropDiag::TruncatedUnescape(_)))
    {
        return out;
    }
    for (key, raw, line) in raw_entries {
        let value = classify(&raw, line, &mut out.diags);
        out.entries.push(PropEntry {
            key,
            value,
            raw,
            line,
        });
    }
    out
}

/// Plain `(key, value)` pairs (raw values), flex3 semantics; entries
/// the Java parser drops (bare keys) are absent.
#[must_use]
pub fn parse_properties(text: &str) -> Vec<(String, String)> {
    parse_properties_detailed(text, false)
        .entries
        .into_iter()
        .map(|e| (e.key, e.raw))
        .collect()
}

fn classify(raw: &str, line: u32, diags: &mut Vec<PropDiag>) -> PropValue {
    if let Some(rest) = raw.strip_prefix(CLASS_REFERENCE) {
        // `value.substring(CLASS_REFERENCE.length(), value.length() - 1).trim()`:
        // the last character is dropped whether or not it is `)`.
        let param_src = rest.strip_suffix(rest.chars().last().unwrap_or(' ')).unwrap_or(rest);
        let parameter = param_src.trim_matches(|c: char| c <= ' ');
        if parameter.is_empty() {
            // Java `parameter.charAt(0)` throws; no entry classification
            // survives (`PropertyText.java:213`).
            diags.push(PropDiag::TruncatedUnescape(0));
            return PropValue::Text(raw.to_string());
        }
        if let Some(inner) = parameter.strip_prefix('"')
            && inner.ends_with('"')
            && !inner[..inner.len().saturating_sub(1)].contains('"')
        {
            return PropValue::ClassRef(Some(inner[..inner.len() - 1].to_string()));
        }
        if parameter == "null" {
            return PropValue::ClassRef(None);
        }
        diags.push(PropDiag::InvalidClassReference(line));
        return PropValue::Text(raw.to_string());
    }
    if raw.starts_with(EMBED) {
        return PropValue::Embed(raw.to_string());
    }
    PropValue::Text(raw.to_string())
}

enum LoadOutcome {
    Entry(String, String),
    Dropped,
    Truncated,
}

fn first_non_ws(line: &str) -> usize {
    line.find(|c: char| !" \t\n\r\u{000C}".contains(c))
        .unwrap_or(line.len())
}

fn physical_lines(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\n' => {
                out.push(std::mem::take(&mut cur));
            }
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                out.push(std::mem::take(&mut cur));
            }
            _ => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// `OrderedProperties.loadProperty` (`:445-507`).
fn load_property(
    prop: &str,
    flex2: bool,
    diags: &mut Vec<PropDiag>,
) -> LoadOutcome {
    let chars: Vec<char> = prop.chars().collect();
    let terminators: &[char] = if flex2 { &['='] } else { &['=', ':', ' ', '\t'] };
    let mut i = 0usize;
    while i < chars.len() {
        let c = chars[i];
        if c == '\\' {
            i += 2;
        } else if terminators.contains(&c) {
            break;
        } else {
            i += 1;
        }
    }
    let raw_key: String = chars[..i.min(chars.len())].iter().collect();
    let raw_key = remove_bad_chars(prop, &raw_key, false, flex2, diags);
    let Some(key_un) = unescape(&raw_key, diags) else {
        return LoadOutcome::Truncated;
    };
    let key: String = key_un.trim_matches(|c: char| c <= ' ').to_string();
    while i < chars.len() && " \t\n\r\u{000C}".contains(chars[i]) {
        i += 1;
    }
    if i >= chars.len() {
        // `prop.charAt(prop_index)` throws; caught -> null entry.
        return LoadOutcome::Dropped;
    }
    if chars[i] == ':' || chars[i] == '=' {
        i += 1;
        while i < chars.len() && " \t\n\r\u{000C}".contains(chars[i]) {
            i += 1;
        }
    }
    let mut j = i;
    while j < chars.len() {
        let c = chars[j];
        if c == '\\' {
            j += 2;
        } else if c == '\n' || c == '\r' || c == '\u{000C}' {
            break;
        } else {
            j += 1;
        }
    }
    let raw_value: String = chars[i..j.min(chars.len())].iter().collect();
    let raw_value = remove_bad_chars(prop, &raw_value, true, flex2, diags);
    let Some(value) = unescape(&raw_value, diags) else {
        return LoadOutcome::Truncated;
    };
    LoadOutcome::Entry(key, value)
}

/// `PropertyText.removeBadChars` flex2 mode (`:148-196`): strip literal
/// `\n`/`\r` (and `"` in values), keeping escaped forms, warning once
/// per call on the first unescaped removal.
fn remove_bad_chars(
    prop_line: &str,
    string: &str,
    is_value: bool,
    flex2: bool,
    diags: &mut Vec<PropDiag>,
) -> String {
    if !flex2 {
        return string.to_string();
    }
    let mut result = string.to_string();
    for bad in ["\\n", "\\r"] {
        result = strip_bad(prop_line, &result, bad, diags);
    }
    if is_value && !string.starts_with(CLASS_REFERENCE) && !string.starts_with(EMBED) {
        result = strip_bad(prop_line, &result, "\"", diags);
    }
    result
}

fn strip_bad(
    prop_line: &str,
    string: &str,
    bad: &str,
    diags: &mut Vec<PropDiag>,
) -> String {
    let bytes: Vec<char> = string.chars().collect();
    let bad_chars: Vec<char> = bad.chars().collect();
    let find = |from: usize, hay: &[char]| -> Option<usize> {
        hay[from..]
            .windows(bad_chars.len())
            .position(|w| w == bad_chars.as_slice())
            .map(|p| p + from)
    };
    let Some(first) = find(0, &bytes) else {
        return string.to_string();
    };
    let mut out = String::new();
    let mut last = 0usize;
    let mut warned = false;
    let mut index = Some(first);
    while let Some(at) = index {
        out.extend(&bytes[last..at]);
        let ignored = at != 0 && bytes[at - 1] == '\\';
        if ignored {
            out.push_str(bad);
        } else if !warned {
            diags.push(PropDiag::RemovedFromProperty(
                bad.to_string(),
                prop_line.to_string(),
            ));
            warned = true;
        }
        last = at + bad_chars.len();
        index = find(last, &bytes);
    }
    out.extend(&bytes[last..]);
    out
}

/// `OrderedProperties.unescape` (`:579-642`) over UTF-16 units.
/// Returns `None` on truncation (diag already pushed).
fn unescape(string: &str, diags: &mut Vec<PropDiag>) -> Option<String> {
    let units: Vec<u16> = string.encode_utf16().collect();
    let mut out: Vec<u16> = Vec::with_capacity(units.len());
    let mut i = 0usize;
    while i < units.len() {
        let c = units[i];
        i += 1;
        if c != u16::from(b'\\') {
            out.push(c);
            continue;
        }
        if i >= units.len() {
            diags.push(PropDiag::TruncatedUnescape(units.len()));
            return None;
        }
        let add = units[i];
        i += 1;
        if add == u16::from(b'u') {
            let mut unicode: u32 = 0;
            for _ in 0..4 {
                if i >= units.len() {
                    diags.push(PropDiag::TruncatedUnescape(units.len()));
                    return None;
                }
                let d = units[i];
                i += 1;
                let v = match char::from_u32(u32::from(d)) {
                    Some(ch) if ch.is_ascii_hexdigit() => {
                        ch.to_digit(16).unwrap_or(0)
                    }
                    _ => {
                        diags.push(PropDiag::MalformedEncoding(string.to_string()));
                        continue;
                    }
                };
                unicode = (unicode << 4) + v;
            }
            out.push(u16::try_from(unicode).unwrap_or(0xFFFD));
        } else {
            out.push(match add {
                x if x == u16::from(b't') => u16::from(b'\t'),
                x if x == u16::from(b'n') => u16::from(b'\n'),
                x if x == u16::from(b'r') => u16::from(b'\r'),
                x if x == u16::from(b'f') => 0x000C,
                other => other,
            });
        }
    }
    Some(String::from_utf16_lossy(&out))
}
