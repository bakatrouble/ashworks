//! Minimal stdlib JSON scanners for the reference fingerprint files.
//!
//! The fingerprints are machine-written with a fixed shape, so a small
//! hand-rolled reader (string/int/bool/string-array/tag-array extraction by
//! key) stays dependency-free. `serde` would be overkill for one test.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

/// Extract `"key": "value"` (JSON string with escapes) from a fingerprint.
#[must_use]
pub fn json_string(text: &str, key: &str) -> Option<String> {
    let rest = after_key(text, key)?;
    parse_json_string(rest).map(|(val, _)| val)
}

/// Extract `"key": "value"` where `"NONE"` and `null` map to `None`.
#[must_use]
pub fn json_opt_string(text: &str, key: &str) -> Option<String> {
    let rest = after_key(text, key)?;
    let trimmed = rest.trim_start();
    if trimmed.starts_with("null") {
        return None;
    }
    let (val, _) = parse_json_string(trimmed)?;
    if val == "NONE" { None } else { Some(val) }
}

/// Whether `"key":` appears in a fingerprint (presence distinguishes an
/// absent optional field from a present-but-empty one, e.g.
/// `"swf_abc_sha256": []` vs no field at all).
#[must_use]
pub fn json_has_key(text: &str, key: &str) -> bool {
    after_key(text, key).is_some()
}

/// Extract `"key": <int>`.
#[must_use]
pub fn json_int(text: &str, key: &str) -> Option<i64> {
    let rest = after_key(text, key)?;
    let trimmed = rest.trim_start();
    let end = trimmed
        .find(|c: char| !c.is_ascii_digit() && c != '-')
        .unwrap_or(trimmed.len());
    trimmed[..end].parse().ok()
}

/// Extract `"key": true|false`.
#[must_use]
pub fn json_bool(text: &str, key: &str) -> Option<bool> {
    let rest = after_key(text, key)?;
    let trimmed = rest.trim_start();
    if trimmed.starts_with("true") {
        Some(true)
    } else if trimmed.starts_with("false") {
        Some(false)
    } else {
        None
    }
}

/// Extract `"key": ["a", "b", ...]` (string array, e.g. `command`).
#[must_use]
pub fn json_string_array(text: &str, key: &str) -> Vec<String> {
    let Some(rest) = after_key(text, key) else {
        return Vec::new();
    };
    let Some(open) = rest.find('[') else {
        return Vec::new();
    };
    let mut items = Vec::new();
    let mut tail = &rest[open + 1..];
    loop {
        tail = tail.trim_start();
        if tail.starts_with(']') || tail.is_empty() {
            break;
        }
        if tail.starts_with(',') {
            tail = &tail[1..];
            continue;
        }
        let Some((val, next)) = parse_json_string(tail) else {
            break;
        };
        items.push(val);
        tail = next;
    }
    items
}

/// Extract `"swf_tags": [["Name", 12], ["Name"], ...]`.
#[must_use]
pub fn json_tag_array(text: &str) -> Vec<(String, Option<u64>)> {
    let Some(rest) = after_key(text, "swf_tags") else {
        return Vec::new();
    };
    let Some(open) = rest.find('[') else {
        return Vec::new();
    };
    let mut tags = Vec::new();
    let mut tail = &rest[open + 1..];
    while let Some(entry) = take_tag_entry(&mut tail) {
        tags.push(entry);
    }
    tags
}

/// Extract `"swc_entries": [{"name": "x", "size": 12}, ...]`.
#[must_use]
pub fn json_swc_entries(text: &str) -> Vec<(String, Option<u64>)> {
    let Some(rest) = after_key(text, "swc_entries") else {
        return Vec::new();
    };
    let Some(open) = rest.find('[') else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut tail = &rest[open + 1..];
    loop {
        tail = tail.trim_start();
        if tail.starts_with(']') || tail.is_empty() {
            break;
        }
        if tail.starts_with(',') {
            tail = &tail[1..];
            continue;
        }
        if !tail.starts_with('{') {
            break;
        }
        let Some(end) = tail.find('}') else {
            break;
        };
        let object = &tail[..=end];
        if let Some(name) = json_string(object, "name") {
            out.push((name, json_int(object, "size").map(i64::cast_unsigned)));
        }
        tail = &tail[end + 1..];
    }
    out
}

/// Extract `"key": {"name": "hex", ...}` (flat string map, e.g.
/// `swf_masked_sha256`); empty map when the key is absent.
#[must_use]
pub fn json_string_map(text: &str, key: &str) -> std::collections::BTreeMap<String, String> {
    let mut out = std::collections::BTreeMap::new();
    let Some(rest) = after_key(text, key) else {
        return out;
    };
    let Some(open) = rest.find('{') else {
        return out;
    };
    let mut tail = &rest[open + 1..];
    loop {
        tail = tail.trim_start();
        if tail.starts_with('}') || tail.is_empty() {
            break;
        }
        if tail.starts_with(',') {
            tail = &tail[1..];
            continue;
        }
        let Some((name, next)) = parse_json_string(tail) else {
            break;
        };
        let next = next.trim_start();
        let Some(after_colon) = next.strip_prefix(':') else {
            break;
        };
        let Some((value, next)) = parse_json_string(after_colon) else {
            break;
        };
        out.insert(name, value);
        tail = next;
    }
    out
}

/// Parse one `["Name", 12]` / `["Name"]` entry, advancing `tail` past it.
/// Returns `None` when the array is exhausted or malformed.
fn take_tag_entry(tail: &mut &str) -> Option<(String, Option<u64>)> {
    loop {
        *tail = tail.trim_start();
        if tail.starts_with(']') || tail.is_empty() {
            return None;
        }
        if tail.starts_with(',') {
            *tail = &tail[1..];
            continue;
        }
        if !tail.starts_with('[') {
            return None;
        }
        *tail = &tail[1..];
        let (name, next) = parse_json_string(tail.trim_start())?;
        *tail = next.trim_start();
        let mut size = None;
        if tail.starts_with(',') {
            *tail = tail[1..].trim_start();
            let end = tail
                .find(|c: char| !c.is_ascii_digit())
                .unwrap_or(tail.len());
            if end > 0 {
                size = tail[..end].parse().ok();
                *tail = &tail[end..];
            }
            *tail = tail.trim_start();
            if tail.starts_with(',') {
                // `["ParseError", 0, "Type"]`: skip the trailing marker.
                if let Some(end) = tail.find(']') {
                    *tail = &tail[end..];
                }
            }
        }
        if tail.starts_with(']') {
            *tail = &tail[1..];
        }
        return Some((name, size));
    }
}

fn after_key<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    let pat = format!("\"{key}\"");
    let mut rest = text;
    loop {
        let at = rest.find(&pat)?;
        let after = rest[at + pat.len()..].trim_start();
        if let Some(value) = after.strip_prefix(':') {
            return Some(value);
        }
        rest = &rest[at + pat.len()..];
    }
}

/// Parse a JSON string literal (opening quote located by the caller);
/// returns the value and the rest.
fn parse_json_string(text: &str) -> Option<(String, &str)> {
    let text = text.trim_start();
    if !text.starts_with('"') {
        return None;
    }
    let mut val = String::new();
    let mut chars = text[1..].char_indices();
    loop {
        let (idx, ch) = chars.next()?;
        if ch == '"' {
            return Some((val, &text[1 + idx + 1..]));
        }
        if ch != '\\' {
            val.push(ch);
            continue;
        }
        let (_, esc) = chars.next()?;
        match esc {
            '"' => val.push('"'),
            '\\' => val.push('\\'),
            '/' => val.push('/'),
            'b' => val.push('\u{0008}'),
            'f' => val.push('\u{000C}'),
            'n' => val.push('\n'),
            'r' => val.push('\r'),
            't' => val.push('\t'),
            'u' => {
                let hex: String = chars.by_ref().take(4).map(|(_, c)| c).collect();
                if hex.len() != 4 {
                    return None;
                }
                match u32::from_str_radix(&hex, 16) {
                    Ok(cp) => val.push(char::from_u32(cp).unwrap_or('\u{FFFD}')),
                    Err(_) => return None,
                }
            }
            _ => return None,
        }
    }
}

/// Replace the volatile catalog fields the reference generator masks:
/// `mod`/`signatureChecksum` numbers and 16+ hex-digit digest `value`s,
/// then trim trailing spaces per line (Python `rebless.py` `canon_catalog`).
#[must_use]
pub fn canon_catalog(text: &str) -> String {
    let mut out = text.replace("\r\n", "\n");
    for (attr, mask, hex) in [
        ("mod=", "<MOD>", false),
        ("signatureChecksum=", "<SIG>", false),
        ("value=", "<DIGEST>", true),
    ] {
        let mut next = String::with_capacity(out.len());
        let mut rest = out.as_str();
        while let Some(at) = rest.find(attr) {
            let after = at + attr.len();
            next.push_str(&rest[..after]);
            let tail = &rest[after..];
            let Some(stripped) = tail.strip_prefix('"') else {
                rest = tail;
                continue;
            };
            let Some(end) = stripped.find('"') else {
                rest = tail;
                continue;
            };
            let raw = &stripped[..end];
            // mod="-1" is the no-mtime sentinel (virtual units); it masks
            // like a digit stamp, mirroring the Python canon_catalog.
            let digits = (!raw.is_empty() && raw.chars().all(|c| c.is_ascii_digit()))
                || (attr == "mod=" && raw == "-1");
            let hexdigits = raw.len() >= 16 && raw.chars().all(|c| c.is_ascii_hexdigit());
            next.push('"');
            if if hex { hexdigits } else { digits } {
                next.push_str(mask);
            } else {
                next.push_str(raw);
            }
            next.push('"');
            rest = &stripped[end + 1..];
        }
        next.push_str(rest);
        out = next;
    }
    let lines: Vec<&str> = out.split('\n').map(str::trim_end).collect();
    let mut canon = lines.join("\n");
    canon.push('\n');
    canon
}

#[cfg(test)]
mod tests {
    use super::canon_catalog;
    use super::json_swc_entries;
    use golden_harness::sha256::sha256_hex;

    #[test]
    fn catalog_masks_match_the_reference_generator() {
        let text = "<?xml version=\"1.0\" encoding =\"utf-8\"?>\n<swc>\n  <script name=\"a/B\" mod=\"1797040452680\" signatureChecksum=\"3642302982\" >\n    <digest value=\"c4461d432ecdd298ffc0bb5d86938e81c07fbf810e47361f716053da28266c07\"   />\n  </script>\n</swc>\n";
        let canon = canon_catalog(text);
        assert_eq!(
            sha256_hex(canon.as_bytes()),
            "28c757b9a8871c08019120a1571e99295bf297192a03b9f8d23de8afb91c2e67"
        );
        // mod="-1" (no-mtime sentinel) masks like a digit stamp.
        assert!(canon_catalog("<script mod=\"-1\" >\n").contains("mod=\"<MOD>\""));
    }

    #[test]
    fn swc_entries_parse_name_and_size() {
        let text = "{\"swc_entries\": [\n {\n  \"name\": \"catalog.xml\",\n  \"size\": 1499\n },\n {\n  \"name\": \"library.swf\",\n  \"size\": 1350\n }\n]}";
        let entries = json_swc_entries(text);
        assert_eq!(
            entries,
            vec![
                ("catalog.xml".to_string(), Some(1499)),
                ("library.swf".to_string(), Some(1350))
            ]
        );
    }
}
