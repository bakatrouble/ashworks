//! Minimal spec.json field extractors (the collector writes controlled
//! JSON, so a hand-rolled reader stays dependency-free).

/// Extract `"key": "value"` (string) from the controlled spec.json.
#[must_use]
pub fn json_str(spec: &str, key: &str) -> Option<String> {
    let pat = format!("\"{key}\"");
    let mut rest = spec;
    loop {
        let i = rest.find(&pat)?;
        let after = rest[i + pat.len()..].trim_start();
        if !after.starts_with(':') {
            rest = &rest[i + pat.len()..];
            continue;
        }
        let after = after[1..].trim_start();
        if after.starts_with("null") {
            return None;
        }
        if !after.starts_with('"') {
            return None;
        }
        let mut val = String::new();
        let mut esc = false;
        for c in after[1..].chars() {
            if esc {
                val.push(c);
                esc = false;
            } else if c == '\\' {
                esc = true;
            } else if c == '"' {
                return Some(val);
            } else {
                val.push(c);
            }
        }
        return None;
    }
}

/// Extract `"key": <int>` from the controlled spec.json.
#[must_use]
pub fn json_int(spec: &str, key: &str) -> Option<i64> {
    let pat = format!("\"{key}\"");
    let i = spec.find(&pat)?;
    let after = spec[i + pat.len()..].trim_start();
    let after = after.strip_prefix(':')?.trim_start();
    if after.starts_with("null") {
        return None;
    }
    let end = after.find(|c: char| !c.is_ascii_digit() && c != '-')?;
    after[..end].parse().ok()
}

/// Extract `"key": [[off,len],...]` from the controlled spec.json.
/// Whitespace inside the array is skipped.
#[must_use]
pub fn json_windows(spec: &str, key: &str) -> Vec<(usize, usize)> {
    let pat = format!("\"{key}\"");
    let mut windows = Vec::new();
    let Some(key_at) = spec.find(&pat) else {
        return windows;
    };
    let after = spec[key_at + pat.len()..].trim_start();
    let Some(after) = after.strip_prefix(':') else {
        return windows;
    };
    let after = after.trim_start();
    if after.starts_with("null") || !after.starts_with('[') {
        return windows;
    }
    // Depth-1 pairs: track bracket depth, parse [num, num] at depth 1.
    let bytes = after.as_bytes();
    let mut cursor = 0usize;
    let mut depth = 0i32;
    while cursor < bytes.len() {
        match bytes[cursor] {
            b'[' => {
                depth += 1;
                if depth == 2 {
                    // Parse [num, num]: skip ws, digits, ws, ',', ws, digits, ws, ']'.
                    let mut pos = cursor + 1;
                    let skip = |mut end: usize| {
                        while end < bytes.len() && bytes[end].is_ascii_whitespace() {
                            end += 1;
                        }
                        end
                    };
                    pos = skip(pos);
                    let a0 = pos;
                    while pos < bytes.len() && bytes[pos].is_ascii_digit() {
                        pos += 1;
                    }
                    if pos == a0 {
                        cursor += 1;
                        depth -= 1;
                        continue;
                    }
                    let a: usize = after[a0..pos].parse().unwrap_or(usize::MAX);
                    pos = skip(pos);
                    if pos >= bytes.len() || bytes[pos] != b',' {
                        cursor += 1;
                        depth -= 1;
                        continue;
                    }
                    pos = skip(pos + 1);
                    let b0 = pos;
                    while pos < bytes.len() && bytes[pos].is_ascii_digit() {
                        pos += 1;
                    }
                    if pos == b0 {
                        cursor += 1;
                        depth -= 1;
                        continue;
                    }
                    let b: usize = after[b0..pos].parse().unwrap_or(usize::MAX);
                    pos = skip(pos);
                    if pos < bytes.len() && bytes[pos] == b']' && a != usize::MAX && b != usize::MAX
                    {
                        windows.push((a, b));
                        cursor = pos + 1;
                        depth -= 2; // consumed inner pair + its close
                        continue;
                    }
                    cursor += 1;
                    depth -= 1;
                } else {
                    cursor += 1;
                }
            }
            b']' => {
                depth -= 1;
                if depth <= 0 {
                    break;
                }
                cursor += 1;
            }
            _ => cursor += 1,
        }
    }
    windows
}

/// Extract `"key": true|false` from the controlled spec.json.
#[must_use]
pub fn json_bool(spec: &str, key: &str) -> Option<bool> {
    let pat = format!("\"{key}\"");
    let i = spec.find(&pat)?;
    let after = spec[i + pat.len()..].trim_start();
    let after = after.strip_prefix(':')?.trim_start();
    if after.starts_with("true") {
        Some(true)
    } else if after.starts_with("false") {
        Some(false)
    } else {
        None
    }
}
