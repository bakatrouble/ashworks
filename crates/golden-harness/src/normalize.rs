//! Golden comparison rules: exit code exact, stdout/stderr/link-report
//! exact after [`normalize`]/[`canonicalize_link_report`], SWF compared
//! as decompressed payload after masking.

/// Every normalization the harness applies, with an id used by
/// `spec.json` notes and the integration matrix. Anything NOT listed here
/// is a hard mismatch — add new normalizations deliberately, with docs.
pub const ALLOWED_DIFFS: &[(&str, &str)] = &[
    (
        "PATHS",
        "absolute FLEX_HOME / workdir / workspace paths replaced with \
         <FLEX_HOME> / <WORKDIR> / <WORKSPACE>",
    ),
    (
        "LINK-MOD",
        "link-report `mod=\"<epoch-millis>\"` build stamps replaced with mod=\"<MOD>\" \
         (includes `now`-millis on generated sources and locale-subresource entries)",
    ),
    (
        "LINK-DEP-ORDER",
        "link-report `<dep/>` lines sorted within each maximal consecutive run, \
         and whole `<script>...</script>` blocks sorted by text; the reference \
         emits both orders nondeterministically across JVM runs \
         (identity-hash iteration), so order is not significant",
    ),
    (
        "STDOUT-SIZE",
        "mxmlc `<file> (N bytes)` progress line size replaced with (SIZE bytes); \
         compressed SWF size wobbles by bytes between runs, asserted separately",
    ),
    (
        "SWF-DATE",
        "SWF metadata `<dc:date>...</dc:date>` compile date replaced with `<dc:date/>`, \
         plus per-case volatile ABC windows from spec.json zeroed. The volatile field is a \
         slow-varying multi-byte little-endian timestamp at a stable offset (3 bytes observed \
         varying; a 4th U32 byte likely varies on hour timescales, so each detected window is \
         margined to (start-1, len+3), e.g. (522,2) -> (521,5)). Discovered by 5x agreeing \
         compiles at bless time (cap 24 bytes, else the collector refuses the case)",
    ),
    (
        "LINE-ENDINGS",
        "CRLF normalized to LF; trailing whitespace per line stripped",
    ),
];

/// Extra path roots to normalize, beyond FLEX_HOME/workspace/workdir.
#[derive(Debug, Default)]
pub struct NormRoots {
    pub flex_home: String,
    pub workdir: String,
    pub workspace: String,
}

/// Normalize volatile bytes in stdout/stderr/link-report before comparison:
/// absolute paths, link-report `mod` stamps, `(N bytes)` sizes, line endings.
#[must_use]
pub fn normalize(text: &str, roots: &NormRoots) -> String {
    let mut out = text.replace("\r\n", "\n");
    if !roots.flex_home.is_empty() {
        out = out.replace(roots.flex_home.as_str(), "<FLEX_HOME>");
    }
    if !roots.workdir.is_empty() {
        out = out.replace(roots.workdir.as_str(), "<WORKDIR>");
    }
    if !roots.workspace.is_empty() {
        out = out.replace(roots.workspace.as_str(), "<WORKSPACE>");
    }
    // link-report build stamps: mod="1510610797727" -> mod="<MOD>"
    out = mask_mod_attr(&out);
    // mxmlc progress: "Hello.swf (265767 bytes)" -> "Hello.swf (SIZE bytes)"
    out = mask_byte_count(&out);
    // Per-line trailing whitespace; single trailing newline.
    let mut lines: Vec<&str> = Vec::new();
    for line in out.split('\n') {
        lines.push(line.trim_end());
    }
    let mut s = lines.join("\n");
    while s.ends_with("\n\n") {
        s.pop();
    }
    if !s.is_empty() && !s.ends_with('\n') {
        s.push('\n');
    }
    s
}

/// Canonicalize a link-report for comparison: [`normalize`], then sorting of
/// each maximal run of consecutive `<dep ... />` lines, then sorting of
/// whole `<script>...</script>` blocks by text.
///
/// The reference emits both `<dep>` order and `<script>` block order
/// nondeterministically across JVM runs (bless-time multi-compile showed
/// run-to-run reorderings with byte-identical content — identity-hash
/// iteration inside the compiler), so byte order is insignificant; sorting
/// makes the golden deterministic. Only whole-line elements of the exact
/// shape `<optional-ws><dep ... />` participate in dep-sorting, and only
/// non-nested `<script>...</script>` spans in block-sorting — anything else
/// breaks the run / stays in place.
#[must_use]
pub fn canonicalize_link_report(text: &str, roots: &NormRoots) -> String {
    let normalized = normalize(text, roots);
    sort_script_blocks(&sort_dep_runs(&normalized))
}

fn sort_dep_runs(text: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut run: Vec<String> = Vec::new();
    let is_dep = |line: &str| {
        let t = line.trim_start();
        t.starts_with("<dep ") && t.trim_end().ends_with("/>")
    };
    let flush = |run: &mut Vec<String>, out: &mut Vec<String>| {
        run.sort();
        out.append(run);
    };
    for line in text.split('\n') {
        if is_dep(line) {
            run.push(line.to_string());
        } else {
            flush(&mut run, &mut out);
            out.push(line.to_string());
        }
    }
    flush(&mut run, &mut out);
    out.join("\n")
}

/// Sort whole `<script>...</script>` spans (non-nested) by text, splicing
/// them back in document order positions.
fn sort_script_blocks(text: &str) -> String {
    const OPEN: &str = "<script";
    const CLOSE: &str = "</script>";
    let mut spans: Vec<(usize, usize)> = Vec::new();
    let mut i = 0;
    while let Some(rel) = text[i..].find(OPEN) {
        let start = i + rel;
        // `<scripts>` (container) is not a block: require a boundary char.
        let after = text[start + OPEN.len()..].chars().next();
        if !matches!(after, Some(' ' | '>' | '\t' | '\n' | '\r')) {
            i = start + 1;
            continue;
        }
        let Some(end_rel) = text[start..].find(CLOSE) else {
            break;
        };
        let end = start + end_rel + CLOSE.len();
        spans.push((start, end));
        i = end;
    }
    if spans.len() < 2 {
        return text.to_string();
    }
    let mut blocks: Vec<&str> = spans.iter().map(|(s, e)| &text[*s..*e]).collect();
    blocks.sort_unstable();
    let mut out = String::with_capacity(text.len());
    let mut prev = 0;
    for ((s, e), b) in spans.iter().zip(blocks.iter()) {
        out.push_str(&text[prev..*s]);
        out.push_str(b);
        prev = *e;
    }
    out.push_str(&text[prev..]);
    out
}

fn mask_mod_attr(s: &str) -> String {
    // Minimal scanner for mod="<digits>".
    let mut out = String::with_capacity(s.len());
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        // No-mtime sentinel for virtual (never-written) units: the
        // reference link report renders mod="-1" where the port renders
        // its no-file fallback 0; both are degenerate stamps.
        if s[i..].starts_with("mod=\"-1\"") {
            out.push_str("mod=\"<MOD>\"");
            i += "mod=\"-1\"".len();
            continue;
        }
        if s[i..].starts_with("mod=\"") {
            let mut j = i + 5;
            while j < bytes.len() && bytes[j].is_ascii_digit() {
                j += 1;
            }
            if j > i + 5 && j < bytes.len() && bytes[j] == b'"' {
                out.push_str("mod=\"<MOD>\"");
                i = j + 1;
                continue;
            }
        }
        out.push(bytes[i] as char);
        i += 1;
    }
    out
}

fn mask_byte_count(s: &str) -> String {
    // Minimal scanner for "(<digits> bytes)".
    let mut out = String::with_capacity(s.len());
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'(' {
            let mut j = i + 1;
            while j < bytes.len() && bytes[j].is_ascii_digit() {
                j += 1;
            }
            if j > i + 1 && s[j..].starts_with(" bytes)") {
                out.push_str("(SIZE bytes)");
                i = j + " bytes)".len();
                continue;
            }
        }
        out.push(bytes[i] as char);
        i += 1;
    }
    out
}
