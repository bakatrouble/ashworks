//! `include "file";` expansion for the ASC adapter (textual inclusion).

use std::path::Path;

use flex_resolve::Source;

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

/// Splice `include "path";` directives with file text (textual inclusion)
/// plus the splice map, so diagnostics landing inside included text can
/// render with their true origin (the reference
/// `[Generated code (use -keep to save): Path: …, Line: …, Column: …]`
/// form). Paths resolve against the including file's directory,
/// recursively with a depth cap; a directive that would re-enter a file
/// already on the include trail is left in place and reported in the
/// third return value as `(expanded_quote_offset, canonical_path)` —
/// the reference's `kError_Parser_FileIncludesItself` trail check
/// (`Parser.java:4839-4845`). A missing/unreadable file is left in place
/// for the source-text layer, which reports the reference
/// `Unable to open included file` diagnostic at the quote.
pub(crate) fn expand_includes_mapped(
    source: &Source,
    text: &str,
) -> (String, Vec<IncludeSegment>, Vec<(usize, String)>) {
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

/// Canonical paths of every file [`expand_includes_mapped`] spliced
/// into `text` (transitive, segment order, deduped). The reference
/// records these via `Source.addFileIncludes`
/// (`SyntaxTreeEvaluator.java:178`) — the included text belongs to the
/// including unit, so staging must never re-stage these files as
/// compilation units of their own.
#[must_use]
pub fn included_file_paths(source: &Source, text: &str) -> Vec<std::path::PathBuf> {
    let (_, segments, _) = expand_includes_mapped(source, text);
    let mut out: Vec<std::path::PathBuf> = Vec::new();
    for seg in &segments {
        let key = Path::new(&seg.file)
            .canonicalize()
            .unwrap_or_else(|_| Path::new(&seg.file).to_path_buf());
        if !out.contains(&key) {
            out.push(key);
        }
    }
    out
}

/// True origin of an expanded-text offset inside an included file:
/// `(file, line, column)` in included-file coordinates for the deepest
/// segment containing `offset`, else `None` (main-file diagnostic).
pub(crate) fn include_origin<'a>(
    segments: &'a [IncludeSegment],
    expanded: &str,
    offset: usize,
) -> Option<(&'a str, u32, u32)> {
    let seg = segments
        .iter()
        .filter(|seg| offset >= seg.start && offset < seg.start + seg.len)
        .min_by_key(|seg| seg.len)?;
    let slice = expanded.get(seg.start..offset)?;
    let file_line = u32::try_from(slice.matches('\n').count()).unwrap_or(u32::MAX) + 1;
    let file_col = match slice.rfind('\n') {
        Some(nl) => u32::try_from(offset - (seg.start + nl + 1)).unwrap_or(u32::MAX) + 1,
        None => u32::try_from(offset - seg.start).unwrap_or(u32::MAX) + 1,
    };
    Some((&seg.file, file_line, file_col))
}

/// Cycle diagnostics in the parse-error tuple shape
/// `(offset, line, column, message)`: line/column are expanded-text
/// coordinates for sorting; rendering remaps through
/// [`include_origin`] to the included file's true origin.
pub(crate) fn cycle_diagnostics(
    expanded: &str,
    cycles: &[(usize, String)],
) -> Vec<(usize, u32, u32, String)> {
    cycles
        .iter()
        .map(|(offset, canonical)| {
            let before = &expanded[..*offset];
            let line = u32::try_from(before.matches('\n').count()).unwrap_or(u32::MAX) + 1;
            let column = u32::try_from(before.rfind('\n').map_or(*offset, |nl| offset - nl - 1))
                .unwrap_or(u32::MAX)
                + 1;
            (
                *offset,
                line,
                column,
                format!("Possible infinite recursion due to this file include: {canonical}."),
            )
        })
        .collect()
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
) -> (String, Vec<IncludeSegment>, Vec<(usize, String)>) {
    const MAX_INCLUDE_DEPTH: usize = 16;
    if depth > MAX_INCLUDE_DEPTH {
        return (text.to_string(), Vec::new(), Vec::new());
    }
    let mut out = String::new();
    let mut segments: Vec<IncludeSegment> = Vec::new();
    let mut cycles: Vec<(usize, String)> = Vec::new();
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
        for (start, quote, end, path) in matches.into_iter().rev() {
            let candidate = Path::new(base_dir).join(&path);
            let canonical = candidate
                .canonicalize()
                .ok()
                .map(|path| path.to_string_lossy().into_owned());
            if let Some(key) = &canonical
                && stack.contains(key)
            {
                // Include trail re-entry (`Parser.java:4839-4845`): the
                // directive stays in place; the caller reports it at
                // the quote's expanded offset.
                cycles.push((line_base + quote, key.clone()));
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
            let (expanded, mut child_segments, mut child_cycles) =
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
            for cycle in &mut child_cycles {
                cycle.0 += seg_start;
            }
            cycles.extend(child_cycles);
            replaced.replace_range(start..end, &expanded);
        }
        out.push_str(&replaced);
    }
    (out, segments, cycles)
}

/// `include "path"` directives in one source line: each entry is
/// `(directive_start, quote_start, quote_end, path)`. Comment/string-aware
/// (directives inside comments or string literals are not directives);
/// the identifier needs word boundaries on both sides so member access
/// (`x.include`) never matches. Returns the matches plus whether a block
/// comment is open at the end of the line (carried across lines).
fn find_includes(line: &str, mut in_block: bool) -> (Vec<(usize, usize, usize, String)>, bool) {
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
                    out.push((start, j, k + 1, path));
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
