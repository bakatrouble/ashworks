//! `include "file";` expansion for the ASC adapter (textual inclusion).

use std::path::Path;

use crate::Source;

/// Splice `include "path";` directives with file text (textual inclusion).
///
/// Paths resolve against the including file's directory, recursively with a
/// depth cap and a canonical-path cycle guard. A missing/unreadable file is
/// left in place for the source-text layer, which reports the reference
/// `Unable to open included file` diagnostic at the quote.
pub(crate) fn expand_includes(source: &Source, text: &str) -> String {
    expand_includes_mapped(source, text).0
}

/// One spliced include region in expanded-text byte coordinates (nested
/// includes nest; the deepest containing region owns a diagnostic).
pub(crate) struct IncludeSegment {
    /// Byte offset of the spliced content in the expanded text.
    pub start: usize,
    /// Byte length of the spliced content.
    pub len: usize,
    /// Display path of the included file (absolute, reference shape).
    pub file: String,
}

/// [`expand_includes`] plus the splice map, so diagnostics landing
/// inside included text can render with their true origin (the
/// reference `[Generated code (use -keep to save): Path: …, Line: …,
/// Column: …]` form).
pub(crate) fn expand_includes_mapped(source: &Source, text: &str) -> (String, Vec<IncludeSegment>) {
    let base_dir = source
        .file_path
        .as_ref()
        .and_then(|path| path.parent())
        .map_or_else(
            || parent_of(&source.name),
            |parent| parent.to_string_lossy().into_owned(),
        );
    expand_text(&base_dir, text, 0, &mut Vec::new())
}

/// Absolute display form of an include candidate (mirrors the
/// `Unable to open included file` diagnostic).
fn display_candidate(candidate: &Path) -> String {
    if candidate.is_absolute() {
        return candidate.to_string_lossy().into_owned();
    }
    std::env::current_dir()
        .unwrap_or_else(|_| Path::new(".").to_path_buf())
        .join(candidate)
        .to_string_lossy()
        .into_owned()
}

/// Parent directory of `name` (`"."` when there is none).
fn parent_of(name: &str) -> String {
    Path::new(name)
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .map_or_else(
            || ".".to_string(),
            |parent| parent.to_string_lossy().into_owned(),
        )
}

/// Recursively splice includes in `text` (files resolve under `base_dir`).
/// `depth` caps nesting; `stack` holds canonical paths of includers for the
/// cycle guard. Comment/string-aware: directives inside comments or string
/// literals are not directives. Matches on one line splice right-to-left so
/// earlier byte offsets stay valid.
fn expand_text(
    base_dir: &str,
    text: &str,
    depth: usize,
    stack: &mut Vec<String>,
) -> (String, Vec<IncludeSegment>) {
    const MAX_INCLUDE_DEPTH: usize = 16;
    if depth > MAX_INCLUDE_DEPTH {
        return (text.to_string(), Vec::new());
    }
    let mut out = String::new();
    let mut segments: Vec<IncludeSegment> = Vec::new();
    let mut in_block = false;
    for line in text.split_inclusive('\n') {
        let (matches, next_block) = find_includes(line, in_block);
        in_block = next_block;
        if matches.is_empty() {
            out.push_str(line);
            continue;
        }
        let line_base = out.len();
        let mut replaced = line.to_string();
        for (start, end, path) in matches.into_iter().rev() {
            let candidate = Path::new(base_dir).join(&path);
            let canonical = candidate
                .canonicalize()
                .ok()
                .map(|path| path.to_string_lossy().into_owned());
            if canonical.as_ref().is_some_and(|key| stack.contains(key)) {
                continue;
            }
            let Some(content) = std::fs::read_to_string(&candidate).ok() else {
                continue;
            };
            if let Some(key) = canonical {
                stack.push(key);
            }
            let child_dir = Path::new(&candidate).parent().map_or_else(
                || base_dir.to_string(),
                |parent| parent.to_string_lossy().into_owned(),
            );
            let (expanded, mut child_segments) =
                expand_text(&child_dir, &content, depth + 1, stack);
            stack.pop();
            let seg_start = line_base + start;
            segments.push(IncludeSegment {
                start: seg_start,
                len: expanded.len(),
                file: display_candidate(&candidate),
            });
            for seg in &mut child_segments {
                seg.start += seg_start;
            }
            segments.extend(child_segments);
            replaced.replace_range(start..end, &expanded);
        }
        out.push_str(&replaced);
    }
    (out, segments)
}

/// `include "path"` directives in one source line: each entry is
/// `(directive_start, quote_end, path)`. Comment/string-aware (directives
/// inside comments or string literals are not directives); the identifier
/// needs word boundaries on both sides so member access (`x.include`)
/// never matches. Returns the matches plus whether a block comment is
/// open at the end of the line (carried across lines).
fn find_includes(line: &str, mut in_block: bool) -> (Vec<(usize, usize, String)>, bool) {
    let bytes = line.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    let mut string: Option<u8> = None;
    while i < bytes.len() {
        let byte = bytes[i];
        if in_block {
            if byte == b'*' && bytes.get(i + 1) == Some(&b'/') {
                in_block = false;
                i += 2;
            } else {
                i += 1;
            }
            continue;
        }
        if let Some(quote) = string {
            if byte == b'\\' {
                i += 2;
                continue;
            }
            if byte == quote {
                string = None;
            }
            i += 1;
            continue;
        }
        if byte == b'/' && bytes.get(i + 1) == Some(&b'/') {
            break;
        }
        if byte == b'/' && bytes.get(i + 1) == Some(&b'*') {
            in_block = true;
            i += 2;
            continue;
        }
        if byte == b'"' || byte == b'\'' {
            string = Some(byte);
            i += 1;
            continue;
        }
        if is_include_at(bytes, i) {
            let start = i;
            let mut j = i + "include".len();
            while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                j += 1;
            }
            let is_quote = |b: u8| b == b'"' || b == b'\'';
            if j < bytes.len() && is_quote(bytes[j]) {
                let quote = bytes[j];
                let path_start = j + 1;
                let mut k = path_start;
                while k < bytes.len() && bytes[k] != quote && bytes[k] != b'\n' {
                    k += 1;
                }
                if k < bytes.len() && bytes[k] == quote {
                    let path = line[path_start..k].to_string();
                    out.push((start, k + 1, path));
                    i = k + 1;
                    continue;
                }
            }
            i = j;
            continue;
        }
        i += 1;
    }
    (out, in_block)
}

/// `true` when `include` starts at `i` with word boundaries on both sides.
fn is_include_at(bytes: &[u8], i: usize) -> bool {
    const WORD: &[u8] = b"include";
    if bytes.len() < i + WORD.len() || &bytes[i..i + WORD.len()] != WORD {
        return false;
    }
    let before_ok = i == 0 || !is_ident_byte(bytes[i - 1]);
    let after_ok = bytes
        .get(i + WORD.len())
        .is_none_or(|byte| !is_ident_byte(*byte));
    before_ok && after_ok
}
/// Word-constituent bytes for directive-boundary checks (`include` vs
/// `x.include` vs `included`).
fn is_ident_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'$'
}
