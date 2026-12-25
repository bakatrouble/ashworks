use ash_prelink::diag::DiagnosticBlock;
use ash_resolve::ReportedCode;

use super::SwfMeta;

/// Parse one `[SWF(...)]` metadata block out of source text (AS3 attribute
/// or MXML `fx:Script` content — the scan is textual either way). Returns
/// the first complete block's key/value pairs; quote-aware, `None` when
/// absent or unterminated.
#[must_use]
pub fn probe_swf_meta(text: &str) -> SwfMeta {
    let mut meta = SwfMeta::default();
    let Some(start) = text.find("[SWF(") else {
        return meta;
    };
    // Balanced parens from the `(` onward (values never nest, but be safe),
    // then the closing `]`.
    let bytes = text.as_bytes();
    let mut i = start + "[SWF".len();
    if bytes.get(i) != Some(&b'(') {
        return meta;
    }
    let mut depth = 0;
    let mut end_paren = None;
    while i < bytes.len() {
        match bytes[i] {
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    end_paren = Some(i);
                    break;
                }
            }
            b'"' | b'\'' => {
                let quote = bytes[i];
                i += 1;
                while i < bytes.len() && bytes[i] != quote {
                    if bytes[i] == b'\\' {
                        i += 1;
                    }
                    i += 1;
                }
            }
            _ => {}
        }
        i += 1;
    }
    let Some(close) = end_paren else {
        return meta;
    };
    let body = &text[start + "[SWF(".len()..close];
    for pair in split_top_level(body, ',') {
        let mut kv = split_top_level(&pair, '=').into_iter();
        let (Some(key), Some(value), None) = (kv.next(), kv.next(), kv.next()) else {
            continue;
        };
        let key = key.trim();
        let value = unquote(&value);
        let slot = match key {
            "width" => &mut meta.width,
            "height" => &mut meta.height,
            "backgroundColor" => &mut meta.background_color,
            "pageTitle" => &mut meta.page_title,
            "frameRate" => &mut meta.frame_rate,
            "scriptRecursionLimit" => &mut meta.script_recursion_limit,
            "scriptTimeLimit" => &mut meta.script_time_limit,
            _ => continue,
        };
        if slot.is_none() {
            *slot = Some(value);
        }
    }
    meta
}

/// Split on `sep` at quote/paren depth zero (single + double quotes,
/// backslash escapes).
fn split_top_level(text: &str, sep: char) -> Vec<String> {
    let mut out = Vec::new();
    let mut depth: i32 = 0;
    let mut quote: Option<char> = None;
    let mut current = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if let Some(q) = quote {
            current.push(c);
            if c == '\\' {
                if let Some(next) = chars.next() {
                    current.push(next);
                }
            } else if c == q {
                quote = None;
            }
            continue;
        }
        match c {
            '"' | '\'' => {
                quote = Some(c);
                current.push(c);
            }
            '(' => {
                depth += 1;
                current.push(c);
            }
            ')' => {
                depth = depth.saturating_sub(1);
                current.push(c);
            }
            c if c == sep && depth == 0 => {
                out.push(current);
                current = String::new();
            }
            _ => current.push(c),
        }
    }
    out.push(current);
    out
}

/// Validate the `[SWF(...)]` integer keys the reference parses strictly
/// (`PreLink.CouldNotParseNumber`: `Could not parse '${num}' as a number
/// for ${attribute}.`, exit 1 with no output). Mirrors `Integer.parseInt`
/// (optional sign, ASCII digits, 32-bit range — no hex, no whitespace).
#[must_use]
pub fn validate_swf_numbers(meta: &SwfMeta) -> Option<DiagnosticBlock> {
    let keys = [
        ("scriptRecursionLimit", &meta.script_recursion_limit),
        ("scriptTimeLimit", &meta.script_time_limit),
        ("frameRate", &meta.frame_rate),
    ];
    for (key, value) in keys {
        if let Some(text) = value
            && text.parse::<i32>().is_err()
        {
            return Some(
                DiagnosticBlock::pathless_line(
                    ash_resolve::ReportedSeverity::Error,
                    format!("Could not parse '{text}' as a number for {key}."),
                )
                .with_code(ReportedCode::Validation),
            );
        }
    }
    None
}

/// Validate the `[SWF(...)]` background color the reference decodes strictly
/// (`PreLink.InvalidBackgroundColor`: `Invalid background color:
/// ${backgroundColor}`, exit 1 with the target as source). Mirrors
/// `Integer.decode` plus the `#RRGGBB` MXML form.
#[must_use]
pub fn validate_swf_background(meta: &SwfMeta) -> Option<String> {
    let raw = meta.background_color.as_deref()?;
    if parse_color(raw).is_none() {
        return Some(raw.to_string());
    }
    None
}

/// Strip one pair of matching single/double quotes.
fn unquote(value: &str) -> String {
    let trimmed = value.trim();
    if trimmed.len() >= 2 {
        let (Some(first), Some(last)) = (trimmed.chars().next(), trimmed.chars().last()) else {
            return trimmed.to_string();
        };
        if (first == '"' && last == '"') || (first == '\'' && last == '\'') {
            return trimmed[1..trimmed.len() - 1].to_string();
        }
    }
    trimmed.to_string()
}

/// MXML root element: local tag name plus the `backgroundColor` attribute,
/// if any. Skips the XML prolog, comments, doctype and processing
/// instructions (the reference reads the same root attributes for style
/// lookup; `width`/`height` root attributes are component bounds, NOT stage
/// size, so only `backgroundColor` is honored here).
#[must_use]
pub fn probe_mxml_root(text: &str) -> Option<(String, Option<String>)> {
    use quick_xml::events::Event;
    use quick_xml::reader::Reader;
    let mut reader = Reader::from_str(text);
    reader.config_mut().check_end_names = false;
    loop {
        match reader.read_event() {
            Ok(Event::Start(e) | Event::Empty(e)) => {
                let tag = e.name().as_ref().to_string();
                let local = tag.rsplit(':').next().unwrap_or(&tag).to_string();
                // Retained tolerant attr scan over the raw event
                // bytes (unquoted values tolerated, as before);
                // quick-xml owns prolog/comment/doctype skipping
                // and the tag boundary.
                let raw = e.as_ref();
                let background = scan_root_attributes(raw, raw.as_bytes(), tag.len());
                return Some((local, background));
            }
            Ok(Event::Eof) | Err(_) => return None,
            Ok(_) => {}
        }
    }
}

/// Quote-aware `backgroundColor` scan from the tag-name end to `>`.
fn scan_root_attributes(text: &str, bytes: &[u8], mut j: usize) -> Option<String> {
    let mut background = None;
    while j < bytes.len() && bytes[j] != b'>' {
        // Skip whitespace and the self-close slash.
        while j < bytes.len() && (bytes[j].is_ascii_whitespace() || bytes[j] == b'/') {
            j += 1;
        }
        if j >= bytes.len() || bytes[j] == b'>' {
            break;
        }
        let name_start = j;
        while j < bytes.len()
            && !bytes[j].is_ascii_whitespace()
            && bytes[j] != b'='
            && bytes[j] != b'>'
            && bytes[j] != b'/'
        {
            j += 1;
        }
        let name = &text[name_start..j];
        while j < bytes.len() && bytes[j].is_ascii_whitespace() {
            j += 1;
        }
        if bytes.get(j) != Some(&b'=') {
            continue;
        }
        j += 1;
        while j < bytes.len() && bytes[j].is_ascii_whitespace() {
            j += 1;
        }
        let value = if bytes.get(j) == Some(&b'"') || bytes.get(j) == Some(&b'\'') {
            let quote = bytes[j];
            j += 1;
            let value_start = j;
            while j < bytes.len() && bytes[j] != quote {
                j += 1;
            }
            let value = text[value_start..j].to_string();
            j += 1;
            value
        } else {
            let value_start = j;
            while j < bytes.len()
                && !bytes[j].is_ascii_whitespace()
                && bytes[j] != b'>'
                && bytes[j] != b'/'
            {
                j += 1;
            }
            text[value_start..j].to_string()
        };
        if name == "backgroundColor" && background.is_none() {
            background = Some(value);
        }
    }
    background
}

/// Parse an int-ish dimension (`"176"`); `None` on garbage (the caller
/// falls back — see the module docs).
#[must_use]
pub fn parse_dim(raw: &str) -> Option<u32> {
    let value: u32 = raw.trim().parse().ok()?;
    (1..=4096).contains(&value).then_some(value)
}

/// Parse a color int: `0xRRGGBB`, `#RRGGBB` (MXML style) or decimal
/// (mirrors `Integer.decode` plus the `#` form the MXML compiler accepts).
#[must_use]
pub fn parse_color(raw: &str) -> Option<(u8, u8, u8)> {
    let trimmed = raw.trim();
    let hex = trimmed
        .strip_prefix('#')
        .or_else(|| trimmed.strip_prefix("0x"))
        .or_else(|| trimmed.strip_prefix("0X"));
    let value: u32 = match hex {
        Some(digits) => u32::from_str_radix(digits, 16).ok()?,
        None => trimmed.parse().ok()?,
    };
    Some((
        u8::try_from((value >> 16) & 0xFF).ok()?,
        u8::try_from((value >> 8) & 0xFF).ok()?,
        u8::try_from(value & 0xFF).ok()?,
    ))
}

/// Parse a strictly positive int (`frameRate`, script limits).
#[must_use]
pub fn parse_positive(raw: &str) -> Option<u32> {
    let value: u32 = raw.trim().parse().ok()?;
    (value > 0).then_some(value)
}
