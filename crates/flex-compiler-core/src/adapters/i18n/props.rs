//! `.properties` parsing for the `I18nAdapter` (line splitting + escapes).
//!
//! Port of `PropertyText.load` handling needed for bundle codegen; kept
//! beside the adapter so `flex-compiler-core` needs no `flex-config`
//! dependency for the same format.

/// Parse one `.properties` file into `(key, value)` pairs.
///
/// Port of `PropertyText.load` handling needed for codegen: `#`/`!`
/// comments, `\` line continuations, `\uXXXX`/`\t`/`\n` escapes,
/// `=`/`:`/whitespace separators (first separator wins). Keys with no
/// separator map to `""`.
#[must_use]
pub fn parse_properties(text: &str) -> Vec<(String, String)> {
    let mut logical: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut in_continuation = false;
    for raw in text.lines() {
        let line = raw.trim_start();
        if !in_continuation && (line.is_empty() || line.starts_with('#') || line.starts_with('!')) {
            continue;
        }
        let mut backslashes = 0;
        for c in raw.chars().rev() {
            if c == '\\' {
                backslashes += 1;
            } else {
                break;
            }
        }
        let continues = backslashes % 2 == 1;
        let mut segment = raw.to_string();
        if continues {
            segment.truncate(segment.len() - 1);
        }
        if in_continuation {
            current.push_str(segment.trim_start());
        } else {
            current = segment;
        }
        if continues {
            in_continuation = true;
        } else {
            logical.push(std::mem::take(&mut current));
            in_continuation = false;
        }
    }
    if !current.is_empty() {
        logical.push(current);
    }
    logical
        .into_iter()
        .filter_map(|line| split_property_line(&line))
        .collect()
}

fn split_property_line(line: &str) -> Option<(String, String)> {
    let bytes: Vec<char> = line.chars().collect();
    let mut i = 0;
    while i < bytes.len() && (bytes[i] == ' ' || bytes[i] == '\t' || bytes[i] == '\u{000C}') {
        i += 1;
    }
    let mut key = String::new();
    let mut sep_at: Option<usize> = None;
    let mut j = i;
    while j < bytes.len() {
        let c = bytes[j];
        if c == '\\' {
            key.push(c);
            if j + 1 < bytes.len() {
                key.push(bytes[j + 1]);
                j += 2;
            } else {
                j += 1;
            }
            continue;
        }
        if c == '=' || c == ':' {
            sep_at = Some(j);
            break;
        }
        if c == ' ' || c == '\t' || c == '\u{000C}' {
            sep_at = Some(j);
            break;
        }
        key.push(c);
        j += 1;
    }
    let Some(sep) = sep_at else {
        if key.is_empty() {
            return None;
        }
        return Some((unescape(&key), String::new()));
    };
    let mut k = sep;
    while k < bytes.len() && (bytes[k] == ' ' || bytes[k] == '\t' || bytes[k] == '\u{000C}') {
        k += 1;
    }
    if k < bytes.len() && (bytes[k] == '=' || bytes[k] == ':') {
        k += 1;
    }
    while k < bytes.len() && (bytes[k] == ' ' || bytes[k] == '\t' || bytes[k] == '\u{000C}') {
        k += 1;
    }
    let value: String = bytes[k..].iter().collect();
    if key.is_empty() {
        return None;
    }
    Some((unescape(&key), unescape(&value)))
}

fn unescape(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('u') => {
                let mut code = String::new();
                for _ in 0..4 {
                    if let Some(h) = chars.next() {
                        code.push(h);
                    }
                }
                if let Ok(n) = u32::from_str_radix(&code, 16) {
                    if let Some(ch) = char::from_u32(n) {
                        out.push(ch);
                        continue;
                    }
                }
                out.push_str("\\u");
                out.push_str(&code);
            }
            Some('t') => out.push('\t'),
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some(other) => out.push(other),
            None => out.push('\\'),
        }
    }
    out
}
