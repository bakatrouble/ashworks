//! `@namespace` / `@import` / `@media` preludes and `@font-face` folding
//! (the `StyleDocumentHandler` at-rule layer).

use crate::model::{CssValue, Declaration, FontFaceRule, FontSource, ParseWarning};

/// `@namespace [prefix] "uri"` → `(prefix, uri)`. The URI may be quoted or
/// a bare `url(…)`; anything else is malformed (Batik logs and skips too).
pub(crate) fn parse_namespace(raw: &str) -> Option<(Option<String>, String)> {
    let parts: Vec<&str> = raw.split_whitespace().collect();
    match parts.as_slice() {
        [uri] => strip_url_or_quotes(uri).map(|uri| (None, uri)),
        [prefix, uri] => {
            if !is_ns_ident(prefix) {
                return None;
            }
            strip_url_or_quotes(uri).map(|uri| (Some(prefix.to_string()), uri))
        }
        _ => None,
    }
}

fn is_ns_ident(prefix: &str) -> bool {
    !prefix.is_empty()
        && prefix != "*"
        && prefix
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || !c.is_ascii())
}

/// `@import "x"` / `@import url(x)` → the target. Never fetched: like
/// `StyleDocumentHandler.importStyle` (a no-op), imports are recorded only.
pub(crate) fn parse_import(raw: &str) -> Option<String> {
    let target = raw.trim().trim_end_matches(';').trim();
    if target.is_empty() {
        return None;
    }
    strip_url_or_quotes(target)
        .filter(|uri| !uri.is_empty())
        .or_else(|| {
            if target.contains(char::is_whitespace) {
                None
            } else {
                Some(target.to_string())
            }
        })
}

fn strip_url_or_quotes(text: &str) -> Option<String> {
    let text = text.trim();
    if let Some(inner) = text
        .strip_prefix("url(")
        .or_else(|| text.strip_prefix("URL("))
        .and_then(|rest| rest.strip_suffix(')'))
    {
        return Some(unquote(inner.trim()).to_string());
    }
    if text.len() >= 2
        && ((text.starts_with('"') && text.ends_with('"'))
            || (text.starts_with('\'') && text.ends_with('\'')))
    {
        Some(unquote(text).to_string())
    } else if text.starts_with('"') || text.starts_with('\'') || text.starts_with("url(") {
        // Unterminated string / url: malformed.
        None
    } else {
        Some(text.to_string())
    }
}

fn unquote(text: &str) -> &str {
    let bytes = text.as_bytes();
    if bytes.len() >= 2
        && ((bytes[0] == b'"' && bytes[bytes.len() - 1] == b'"')
            || (bytes[0] == b'\'' && bytes[bytes.len() - 1] == b'\''))
    {
        &text[1..text.len() - 1]
    } else {
        text
    }
}

/// Split a `@media` prelude on top-level `and` (case-insensitive),
/// respecting parentheses and quotes: `(a: "x") and (b: 2)`.
pub(crate) fn split_media_queries(prelude: &str) -> Vec<String> {
    let chars: Vec<char> = prelude.chars().collect();
    let mut queries = Vec::new();
    let mut depth = 0usize;
    let mut quote: Option<char> = None;
    let mut start = 0;
    let mut index = 0;
    while index < chars.len() {
        let char = chars[index];
        if let Some(open) = quote {
            if char == open {
                quote = None;
            }
            index += 1;
            continue;
        }
        match char {
            '"' | '\'' => quote = Some(char),
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            _ => {
                if depth == 0 && (char == 'a' || char == 'A') {
                    let rest: String = chars[index..].iter().collect();
                    let word = rest
                        .split(|c: char| !c.is_ascii_alphabetic())
                        .next()
                        .unwrap_or("");
                    if word.eq_ignore_ascii_case("and") {
                        let before = chars[start..index]
                            .iter()
                            .collect::<String>()
                            .trim()
                            .to_string();
                        if !before.is_empty() {
                            queries.push(before);
                        }
                        index += 3;
                        start = index;
                        continue;
                    }
                }
            }
        }
        index += 1;
    }
    let tail = chars[start..].iter().collect::<String>().trim().to_string();
    if !tail.is_empty() {
        queries.push(tail);
    }
    queries
}

/// Split a selector prelude on top-level commas, respecting `()` and
/// quotes (same rule as `selector`'s private splitter).
pub(crate) fn split_selectors(prelude: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut depth = 0usize;
    let mut quote: Option<char> = None;
    let mut start = 0;
    for (index, char) in prelude.char_indices() {
        if let Some(open) = quote {
            if char == open {
                quote = None;
            }
            continue;
        }
        match char {
            '"' | '\'' => quote = Some(char),
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                let part = prelude[start..index].trim().to_string();
                if !part.is_empty() {
                    parts.push(part);
                }
                start = index + 1;
            }
            _ => {}
        }
    }
    let tail = prelude[start..].trim().to_string();
    if !tail.is_empty() {
        parts.push(tail);
    }
    parts
}

/// Fold `@font-face` descriptors the way `FontFaceRule.initialize` does:
/// `fontFamily` → [`FontFaceRule::family`], weight/style → bold/italic
/// (first comma item only; `bold*` or `>= 700`; `italic`/`oblique`),
/// `src:` → [`FontFaceRule::sources`]; everything else stays raw in
/// [`FontFaceRule::extra`].
pub(crate) fn build_font_face(
    declarations: Vec<Declaration>,
    line: u32,
    warnings: &mut Vec<ParseWarning>,
) -> FontFaceRule {
    let mut rule = FontFaceRule {
        line,
        ..FontFaceRule::default()
    };
    let find = |names: &[&str]| {
        declarations.iter().find(|declaration| {
            names
                .iter()
                .any(|name| declaration.name.eq_ignore_ascii_case(name))
        })
    };
    if let Some(declaration) = find(&["font-family", "fontFamily"]) {
        rule.family = Some(unquote(&declaration.value.to_flex_string()).to_string());
    }
    if let Some(declaration) = find(&["font-weight", "fontWeight"]) {
        let first = first_item(&declaration.value);
        rule.bold = font_face_rule_is_bold(&first);
    }
    if let Some(declaration) = find(&["font-style", "fontStyle"]) {
        let first = first_item(&declaration.value);
        rule.italic = font_face_rule_is_italic(&first);
    }
    if let Some(declaration) = find(&["src"]) {
        rule.sources = font_sources(&declaration.value, warnings, line);
    }
    for declaration in declarations {
        if [
            "font-family",
            "fontfamily",
            "font-weight",
            "fontweight",
            "font-style",
            "fontstyle",
            "src",
        ]
        .iter()
        .any(|name| declaration.name.eq_ignore_ascii_case(name))
        {
            continue;
        }
        rule.extra.push(declaration);
    }
    rule
}

/// Java `FontFaceRule.isBold(String)` static (`FontFaceRule.java:344-377`)
/// on the first comma token (`FontFaceRule.java:281-284`): one leading
/// `"` stripped, then a trailing `"` when present (`:350-356`); bold is
/// a `bold` prefix or an integer weight >= 700.
pub(crate) fn font_face_rule_is_bold(value: &str) -> bool {
    let normalized = font_face_normalized(first_token(value));
    normalized.starts_with("bold") || normalized.parse::<i32>().is_ok_and(|w| w >= 700)
}

/// Java `FontFaceRule.isItalic(String)` static (`FontFaceRule.java:317-335`)
/// on the first comma token (`FontFaceRule.java:270-273`): equals
/// `italic` or `oblique` after the same quote stripping (`:323-329`).
pub(crate) fn font_face_rule_is_italic(value: &str) -> bool {
    let normalized = font_face_normalized(first_token(value));
    normalized == "italic" || normalized == "oblique"
}

fn first_token(value: &str) -> &str {
    value.split(',').next().unwrap_or(value)
}

fn font_face_normalized(value: &str) -> String {
    let mut text = value.trim().to_ascii_lowercase();
    if text.starts_with('"') {
        text = text[1..].to_string();
        if text.ends_with('"') {
            text.pop();
        }
    }
    text
}

fn first_item(value: &CssValue) -> String {
    match value {
        CssValue::List(items) => items.first().map_or_default(CssValue::to_flex_string),
        single => single.to_flex_string(),
    }
}

/// `src:` entries: `local("…")` → [`FontSource::Local`], `url(…)` →
/// [`FontSource::Url`], mirroring `FontFaceRule.getLocations` (anything
/// else is ignored with a warning).
fn font_sources(value: &CssValue, warnings: &mut Vec<ParseWarning>, line: u32) -> Vec<FontSource> {
    let items = match value {
        CssValue::List(items) => items.clone(),
        single => vec![single.clone()],
    };
    let mut sources = Vec::new();
    for item in items {
        match item {
            CssValue::Function { name, args } if name.eq_ignore_ascii_case("local") => {
                if let Some(first) = args.first() {
                    sources.push(FontSource::Local(unquote(first).to_string()));
                }
            }
            CssValue::Function { name, args } if name.eq_ignore_ascii_case("url") => {
                if let Some(first) = args.first() {
                    sources.push(FontSource::Url(unquote(first).to_string()));
                }
            }
            CssValue::Url(url) => sources.push(FontSource::Url(unquote(&url).to_string())),
            other => warnings.push(ParseWarning::new(
                line,
                format!(
                    "ignoring unsupported @font-face src entry {}",
                    other.to_flex_string()
                ),
            )),
        }
    }
    sources
}
