//! `<…Script>` body extraction for the shadow scorer.

/// Decode XML entities (script bodies) and unwrap CDATA.
pub(crate) fn decode_script(body: &str) -> String {
    let trimmed = body.trim();
    let inner = trimmed
        .strip_prefix("<![CDATA[")
        .and_then(|b| b.strip_suffix("]]>"))
        .unwrap_or(body);
    inner
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

/// Extract `<…Script>` bodies (any prefix) from MXML text.
pub(crate) fn script_bodies(text: &str) -> Vec<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] != b'<' {
            i += 1;
            continue;
        }
        let name_start = i + 1;
        let mut j = name_start;
        while j < bytes.len()
            && (bytes[j].is_ascii_alphanumeric() || matches!(bytes[j], b'_' | b'-' | b'.' | b':'))
        {
            j += 1;
        }
        if j == name_start {
            i += 1;
            continue;
        }
        let name = &text[name_start..j];
        let local = name.rsplit(':').next().unwrap_or(name);
        if !local.eq_ignore_ascii_case("script") {
            i = j;
            continue;
        }
        // Find '>' of the opening tag, respecting quotes.
        let mut k = j;
        let mut quote: Option<u8> = None;
        while k < bytes.len() {
            if quote == Some(bytes[k]) {
                quote = None;
            } else if quote.is_none() && (bytes[k] == b'"' || bytes[k] == b'\'') {
                quote = Some(bytes[k]);
            } else if quote.is_none() && bytes[k] == b'>' {
                break;
            }
            k += 1;
        }
        if k >= bytes.len() {
            break;
        }
        if text[..=k].ends_with("/>") {
            i = k + 1;
            continue;
        }
        let close = format!("</{name}>");
        match text[k + 1..].find(&close) {
            Some(idx) => {
                out.push(decode_script(&text[k + 1..k + 1 + idx]));
                i = k + 1 + idx + close.len();
            }
            None => break,
        }
    }
    out
}
