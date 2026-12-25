//! `.properties` directive handling for resource bundles
//! (`PropertyText.load`, `PropertyText.java:97-130,207-255`):
//! Java `Properties` parsing, then `ClassReference(...)` /
//! `Embed(...)` value directives. Invalid directives are
//! compiler errors that abort the SWC; valid `ClassReference`
//! parameters seed the bundle dependency closure
//! (`dependency_units`). Valid `Embed` sources are harvested
//! for archiving (`I18nCompiler.java:219-241` archive mode:
//! the asset file joins the SWC next to the properties file).

use std::path::Path;

use ash_prelink::diag::DiagnosticBlock;
use ash_resolve::ReportedCode;

/// One parsed properties entry: decoded key/value, the
/// 1-based physical line where the entry starts, and that
/// raw line's text (for error excerpts).
pub struct Entry {
    pub value: String,
    pub line: usize,
    pub raw_line: String,
}

/// Directive validation outcome for one bundle file.
pub struct Directives {
    /// Valid `ClassReference` class names (dotted, as written).
    pub class_refs: Vec<String>,
    /// `Embed(...)` source values as written (before any
    /// `#symbol` split), in file order. Only meaningful when
    /// `errors` is empty (an unresolvable source aborts).
    pub embeds: Vec<String>,
    /// Fully formatted error text (empty when clean); derived from
    /// [`Self::blocks`] and kept for callers/tests that inspect text.
    pub errors: String,
    /// Typed error blocks in emission order.
    pub blocks: Vec<DiagnosticBlock>,
}

/// Parse Java `.properties` text into entries (comments,
/// continuations, key terminators, escapes).
#[must_use]
pub fn parse_properties(text: &str) -> Vec<(String, Entry)> {
    let physical: Vec<&str> = text.lines().collect();
    let mut logical: Vec<(usize, String)> = Vec::new();
    let mut i = 0;
    while i < physical.len() {
        let start = i + 1;
        let mut line = physical[i].to_string();
        while ends_with_odd_backslashes(&line) && i + 1 < physical.len() {
            line.pop();
            i += 1;
            let next = physical[i].trim_start();
            line.push_str(next);
        }
        logical.push((start, line));
        i += 1;
    }
    let mut out = Vec::new();
    for (lineno, line) in &logical {
        let raw = physical.get(lineno - 1).copied().unwrap_or("").to_string();
        if let Some(entry) = parse_entry(line, *lineno, raw) {
            out.push(entry);
        }
    }
    out
}

fn ends_with_odd_backslashes(line: &str) -> bool {
    let mut count = 0usize;
    for ch in line.chars().rev() {
        if ch == '\\' {
            count += 1;
        } else {
            break;
        }
    }
    count % 2 == 1
}

fn parse_entry(line: &str, lineno: usize, raw: String) -> Option<(String, Entry)> {
    let chars: Vec<char> = line.chars().collect();
    let mut i = 0usize;
    // Java: leading whitespace skipped; comment/blank lines.
    while i < chars.len() && chars[i].is_whitespace() {
        i += 1;
    }
    if i >= chars.len() || chars[i] == '#' || chars[i] == '!' {
        return None;
    }
    // Key until unescaped '=', ':', or whitespace.
    let mut key = String::new();
    while i < chars.len() {
        let ch = chars[i];
        if ch == '\\' && i + 1 < chars.len() {
            let (decoded, used) = decode_escape(&chars, i);
            key.push_str(&decoded);
            i += used;
        } else if ch == '=' || ch == ':' || ch.is_whitespace() {
            break;
        } else {
            key.push(ch);
            i += 1;
        }
    }
    // Skip whitespace, one optional separator, more whitespace.
    while i < chars.len() && chars[i].is_whitespace() {
        i += 1;
    }
    if i < chars.len() && (chars[i] == '=' || chars[i] == ':') {
        i += 1;
        while i < chars.len() && chars[i].is_whitespace() {
            i += 1;
        }
    }
    let mut value = String::new();
    while i < chars.len() {
        let ch = chars[i];
        if ch == '\\' && i + 1 < chars.len() {
            let (decoded, used) = decode_escape(&chars, i);
            value.push_str(&decoded);
            i += used;
        } else {
            value.push(ch);
            i += 1;
        }
    }
    Some((
        key,
        Entry {
            value,
            line: lineno,
            raw_line: raw,
        },
    ))
}

/// Java `Properties.loadConvert`: `\t \n \r \f \\ \uXXXX`;
/// other escaped chars lose the backslash.
fn decode_escape(chars: &[char], at: usize) -> (String, usize) {
    let next = chars[at + 1];
    let simple = match next {
        't' => Some(('\t', 2)),
        'n' => Some(('\n', 2)),
        'r' => Some(('\r', 2)),
        'f' => Some(('\u{c}', 2)),
        'u' => {
            // possibly repeated u (Java tolerates \uuXXXX)
            let mut j = at + 1;
            while j < chars.len() && chars[j] == 'u' {
                j += 1;
            }
            if j + 4 <= chars.len() {
                let hex: String = chars[j..j + 4].iter().collect();
                if let Ok(code) = u32::from_str_radix(&hex, 16)
                    && let Some(ch) = char::from_u32(code)
                {
                    return (ch.to_string(), j + 4 - at);
                }
            }
            Some(('u', 2))
        }
        other => Some((other, 2)),
    };
    match simple {
        Some((ch, used)) => (ch.to_string(), used),
        None => (String::new(), 1),
    }
}

const CLASS_REF_PREFIX: &str = "ClassReference(";
const EMBED_PREFIX: &str = "Embed(";

/// Validate one bundle file's directives (`PropertyText.load` and
/// `AtEmbed.create` error shapes). The display path argument is
/// used in error rows; the directory resolves `Embed` sources.
#[must_use]
pub fn validate_directives(text: &str, file: &str, dir: &Path) -> Directives {
    let mut class_refs = Vec::new();
    let mut embeds = Vec::new();
    let mut blocks: Vec<DiagnosticBlock> = Vec::new();
    for (_key, entry) in parse_properties(text) {
        let value = entry.value.as_str();
        if let Some(rest) = value.strip_prefix(CLASS_REF_PREFIX) {
            // Java drops the last char blindly (assumed ')').
            let param_source = if rest.is_empty() {
                ""
            } else {
                &rest[..rest.len().saturating_sub(1)]
            };
            let param = param_source.trim_matches(|c: char| c <= ' ');
            if param.is_empty() {
                // `parameter.charAt(0)` throws; compc catches
                // and prints the throwable message.
                blocks.push(
                    DiagnosticBlock::pathless_error("Index 0 out of bounds for length 0")
                        .with_code(ReportedCode::Validation),
                );
                return Directives {
                    class_refs,
                    embeds,
                    errors: render_raw_blocks(&blocks),
                    blocks,
                };
            }
            if param == "null" {
                continue;
            }
            let valid = param.len() >= 2
                && param.starts_with('"')
                && param[1..].find('"') == Some(param.len() - 2);
            if valid {
                class_refs.push(param[1..param.len() - 1].to_string());
            } else {
                blocks.push(
                    DiagnosticBlock::generic_excerpt(
                        file,
                        u32::try_from(entry.line).unwrap_or(u32::MAX),
                        false,
                        "Invalid ClassReference directive in resource bundle.  It must contain a single String parameter.",
                        &entry.raw_line,
                    )
                    .with_code(ReportedCode::ResourceBundle),
                );
            }
        } else if value.starts_with(EMBED_PREFIX) {
            if let Some(source) = embed_source(value) {
                embeds.push(source);
            }
            embed_errors(value, &entry, file, dir, &mut blocks);
        }
    }
    Directives {
        class_refs,
        embeds,
        errors: render_raw_blocks(&blocks),
        blocks,
    }
}

/// Raw rendering of directive blocks (each row followed by a blank line).
fn render_raw_blocks(blocks: &[DiagnosticBlock]) -> String {
    let mut out = String::new();
    for block in blocks {
        out.push_str(&block.render());
        out.push('\n');
    }
    out
}

/// `Embed(...)` validation: unresolvable or missing source
/// logs `InvalidEmbed` twice (once from
/// `tokenizeAndResolveSource`, once from `create`); a missing
/// source parameter logs once. A resolvable source is valid
/// and harvested into `Directives.embeds` for archiving.
fn embed_errors(
    value: &str,
    entry: &Entry,
    file: &str,
    dir: &Path,
    blocks: &mut Vec<DiagnosticBlock>,
) {
    let row = || {
        DiagnosticBlock::generic_excerpt(
            file,
            u32::try_from(entry.line).unwrap_or(u32::MAX),
            false,
            format!("Invalid Embed directive in stylesheet - can't resolve source '{value}'."),
            &entry.raw_line,
        )
        .with_code(ReportedCode::ResourceBundle)
    };
    match embed_source(value) {
        None => blocks.push(row()),
        Some(source) => {
            let path_part = source.split('#').next().unwrap_or(&source);
            let resolved = dir.join(path_part).is_file()
                || Path::new(path_part).is_file()
                || Path::new(path_part).is_absolute();
            if !resolved {
                blocks.push(row());
                blocks.push(row());
            }
        }
    }
}

/// The `source` parameter of an `Embed(...)` directive: a
/// `source=` named value (either quote) or the first
/// positional string (either quote).
fn embed_source(value: &str) -> Option<String> {
    let inner = value.strip_prefix(EMBED_PREFIX)?;
    let inner = inner.strip_suffix(')').unwrap_or(inner);
    for part in split_params(inner) {
        let part = part.trim();
        if let Some(rest) = part.strip_prefix("source") {
            let rest = rest.trim_start();
            if let Some(after_eq) = rest.strip_prefix('=') {
                return unquote(after_eq.trim());
            }
        }
        if part.starts_with('"') || part.starts_with('\'') {
            return unquote(part);
        }
    }
    None
}

fn split_params(inner: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    for ch in inner.chars() {
        match quote {
            Some(q) => {
                current.push(ch);
                if ch == q {
                    quote = None;
                }
            }
            None if ch == '"' || ch == '\'' => {
                quote = Some(ch);
                current.push(ch);
            }
            None if ch == ',' => {
                out.push(std::mem::take(&mut current));
            }
            None => current.push(ch),
        }
    }
    out.push(current);
    out
}

fn unquote(text: &str) -> Option<String> {
    let mut chars = text.chars();
    let open = chars.next()?;
    if open != '"' && open != '\'' {
        return None;
    }
    let mut out = String::new();
    for ch in chars {
        if ch == open {
            return Some(out);
        }
        out.push(ch);
    }
    None
}

/// Dotted class name to colon form (`mx.controls.Alert` →
/// `mx.controls:Alert`) for the dependency walker.
#[must_use]
pub fn to_def(name: &str) -> String {
    if name.contains(':') {
        return name.to_string();
    }
    match name.rfind('.') {
        Some(dot) => {
            let mut out = name.to_string();
            out.replace_range(dot..=dot, ":");
            out
        }
        None => name.to_string(),
    }
}
