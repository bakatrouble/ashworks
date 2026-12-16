//! Java-parity comparator masks for the reference (golden) compare:
//! link-report element-run ordering, the `_embed_css_` mangled-name
//! trailing hash, ABC debug-file path reconstruction, and generated
//! backing-field names (`_<digits><prop>`). All rules are documented
//! in [`crate::normalize::ALLOWED_DIFFS`] (`LINK-DEP-ORDER`,
//! `EMBED-MANGLED-HASH`, `ABC-DEBUG-PATH`, `BACKING-NAME-HASH`);
//! anything they do not cover stays byte-exact.

use std::borrow::Cow;

/// Element kinds whose link-report lines `DependencyWalker.dump`
/// emits by iterating hash-backed collections: `<def>`/`<pre>`/`<dep>`
/// per script (`DependencyWalker.java:307`, `:311`, `:315` iterator
/// loops) and `<ext>`/`<missing>` under `<external-defs>`
/// (`DependencyWalker.java:326`, `:334`). `defs` itself is a
/// `HashMap` key set (`DependencyWalker.java:121`).
const ELEMENT_KINDS: &[&str] = &["def", "pre", "dep", "ext", "missing"];

/// Sort each maximal consecutive run of same-kind self-closing
/// element lines (`<def … />` etc.). Runs never merge across a
/// different kind or a non-element line, and line content is exact —
/// a different id set still diverges after sorting.
#[must_use]
pub(crate) fn sort_element_runs(text: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut run: Vec<String> = Vec::new();
    let mut run_kind: Option<&'static str> = None;
    for line in text.split('\n') {
        match (element_kind(line), run_kind) {
            (Some(kind), Some(current)) if kind == current => run.push(line.to_string()),
            (Some(kind), _) => {
                run.sort();
                out.append(&mut run);
                run_kind = Some(kind);
                run.push(line.to_string());
            }
            (None, _) => {
                run.sort();
                out.append(&mut run);
                run_kind = None;
                out.push(line.to_string());
            }
        }
    }
    run.sort();
    out.append(&mut run);
    out.join("\n")
}

fn element_kind(line: &str) -> Option<&'static str> {
    let t = line.trim_start();
    if !t.trim_end().ends_with("/>") {
        return None;
    }
    for kind in ELEMENT_KINDS {
        if t.starts_with(&format!("<{kind} ")) || t.starts_with(&format!("<{kind}/>")) {
            return Some(*kind);
        }
    }
    None
}

/// Carrier-name prefixes `AtEmbed.createMangledName` mangles with a
/// trailing `_<abs(hash)>`: CSS embeds (`_embed_css_`), MXML `@Embed`
/// attribute carriers (`_embed_mxml_`, `AtEmbed.create.java:236,320`).
const EMBED_MARKERS: &[&str] = &["_embed_css_", "_embed_mxml_"];

/// Mask the trailing `_<digits>` segment (at least six digits) of
/// `AtEmbed` carrier names (`_embed_css_…`, `_embed_mxml_…`): `…_<HASH>`.
/// `AtEmbed.createMangledName` appends `'_' + Math.abs(hash)`
/// (`AtEmbed.java:395`) over `attrs.hashCode()` (`:358`) xor the
/// resolved file's `hashCode()` (`:369`) — absolute paths, so the
/// segment is bless-machine-specific. Only the final segment masks;
/// the stem before it stays byte-exact, as does every non-carrier.
#[must_use]
pub(crate) fn mask_embed_css_trailing_hash(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    loop {
        let next = EMBED_MARKERS
            .iter()
            .filter_map(|marker| rest.find(marker).map(|at| (at, *marker)))
            .min_by_key(|(at, _)| *at);
        let Some((at, marker)) = next else {
            break;
        };
        let token_start = at;
        let after = &rest[token_start + marker.len()..];
        let token_len = marker.len()
            + after
                .bytes()
                .take_while(|b| b.is_ascii_alphanumeric() || *b == b'_' || *b == b'$')
                .count();
        let token = &rest[token_start..token_start + token_len];
        let tail = &rest[token_start + token_len..];
        out.push_str(&rest[..token_start]);
        match trailing_hash_segment(token) {
            Some(cut) if embed_name_boundary(tail.chars().next()) => {
                out.push_str(&token[..cut]);
                out.push_str("_<HASH>");
            }
            _ => out.push_str(token),
        }
        rest = tail;
    }
    out.push_str(rest);
    out
}

/// Split a generated backing-field name `_<digits><prop>` into its
/// `(digits, prop)` parts, when the whole string has that shape: `_`,
/// 1–10 ASCII digits with no leading zero (single `0` allowed), then a
/// non-empty identifier (`[A-Za-z_$][A-Za-z0-9_$]*`).
///
/// Generated `[Bindable]`/`[Managed]` backing fields are the only
/// systematic names of this shape (reference hash prefix; the port
/// uses a stable Rust hash). A user field matching the shape masks
/// the same way — the property suffix stays exact, so different
/// properties still diverge.
#[must_use]
pub(crate) fn backing_name_split(s: &str) -> Option<(&str, &str)> {
    let rest = s.strip_prefix('_')?;
    let digit_len = rest.bytes().take_while(u8::is_ascii_digit).count();
    if digit_len == 0 || digit_len > 10 {
        return None;
    }
    let (digits, prop) = rest.split_at(digit_len);
    if digits.len() > 1 && digits.starts_with('0') {
        return None;
    }
    let mut chars = prop.chars();
    let first = chars.next()?;
    if !(first.is_ascii_alphabetic() || first == '_' || first == '$') {
        return None;
    }
    if !chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$') {
        return None;
    }
    Some((digits, prop))
}

/// Mask a generated backing-field name: `_<digits><prop>` becomes
/// `_<HASH><prop>`. Non-matching strings are returned unchanged.
#[must_use]
pub(crate) fn mask_backing_name(s: &str) -> Cow<'_, str> {
    match backing_name_split(s) {
        Some((_, prop)) => Cow::Owned(format!("_<HASH>{prop}")),
        None => Cow::Borrowed(s),
    }
}

/// Byte form of [`mask_backing_name`] for ABC string-pool entries:
/// valid UTF-8 in backing shape is masked; anything else (binary or
/// modified-UTF-8 strings, ordinary names) is copied through
/// unchanged. The Python bless twin mirrors this exactly.
#[must_use]
pub(crate) fn normalize_backing_name_bytes(bytes: &[u8]) -> Cow<'_, [u8]> {
    let Ok(s) = std::str::from_utf8(bytes) else {
        return Cow::Borrowed(bytes);
    };
    match mask_backing_name(s) {
        Cow::Owned(masked) => Cow::Owned(masked.into_bytes()),
        Cow::Borrowed(_) => Cow::Borrowed(bytes),
    }
}

/// Byte offset in `token` of the `_` starting a trailing
/// `_<digits{6,}>` segment, when the final `_`-segment is all digits.
fn trailing_hash_segment(token: &str) -> Option<usize> {
    let cut = token.rfind('_')?;
    let digits = &token[cut + 1..];
    if digits.len() >= 6 && digits.bytes().all(|b| b.is_ascii_digit()) && cut > 0 {
        Some(cut)
    } else {
        None
    }
}

/// Split an ABC string in `BytecodeEmitter` debug-file reconstruction
/// form into `(directory, suffix)` at the first `;`, where the suffix
/// keeps the `;;file` / `;relative;file` shape verbatim. Returns `None`
/// for anything outside the reconstructed shapes:
///
/// - `BytecodeEmitter.java:146-174` (verified in the SDK sources)
///   rebuilds debug file names only for source-path / source-list /
///   resource-container / root owners. With an empty relative path it
///   splices `;;` before the basename (`:158-162`):
///   `<dir>;;<basename>`. With a relative path such as `mx/controls` it
///   splices `;<relative>;<basename>` after the prefix preceding the
///   relative path (`:166-172`). `-debug=true` is what makes
///   `DebugFile` operands (and therefore these strings) appear at all
///   (`:133-136` debuggable gate).
/// - The directory segment is the workdir slot: absolute (`/…` or a
///   drive `C:/…` / `C:\…` prefix) as Java reconstructs from the
///   canonical source name (`BytecodeEmitter.java:146-174`), or the
///   literal `.` the port emits for a cwd-relativized `DebugFile`
///   (FLEX-8 reproducible naming; same semantic slot as Java's
///   absolute cwd). The basename segment must be non-empty with no
///   separator, and every middle segment must be a non-empty relative
///   path fragment not starting with a separator. Plain paths (no
///   `;`) are handled by [`plain_debug_path_split`] in
///   [`normalize_debug_path`].
#[must_use]
pub(crate) fn debug_path_split(s: &str) -> Option<(&str, &str)> {
    let cut = s.find(';')?;
    let (dir, rest) = s.split_at(cut);
    if !is_absolute_dir(dir) && dir != "." {
        return None;
    }
    let suffix = &rest[1..];
    if let Some(basename) = suffix.strip_prefix(';') {
        // `;;file` form: exactly one basename segment follows.
        if !basename.is_empty() && !basename.contains([';', '/', '\\']) {
            return Some((dir, suffix));
        }
        return None;
    }
    // `;relative;file` form: at least one relative segment, then basename.
    let segments: Vec<&str> = suffix.split(';').collect();
    if segments.len() < 2 {
        return None;
    }
    let (basename, middle) = segments.split_last()?;
    if basename.is_empty() || basename.contains('/') || basename.contains('\\') {
        return None;
    }
    for seg in middle {
        if seg.is_empty()
            || seg.starts_with('/')
            || seg.starts_with('\\')
            || seg.chars().any(|c| c.is_whitespace() || c == ';')
        {
            return None;
        }
    }
    Some((dir, suffix))
}

/// Split a plain source path into `(directory, basename)` at the
/// last separator, narrowly: absolute (`/…` or drive prefix) with at
/// least two separators, or cwd-relative (`./…`, the port's FLEX-8
/// reproducible `DebugFile` form; one leading separator suffices);
/// no empty segments, no `;`, no ASCII whitespace/control, no `:`
/// outside the drive prefix; basename non-empty, not `.`-led, ending
/// (case-insensitively) in `.as`/`.mxml`/`.fxg` with a non-empty
/// stem. Anything else (other relative paths, basenames, non-source
/// absolute paths) stays byte-exact — the suffix scope bounds false
/// positives on arbitrary pool strings.
#[must_use]
pub(crate) fn plain_debug_path_split(s: &str) -> Option<(&str, &str)> {
    let bytes = s.as_bytes();
    let drive = bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && (bytes[2] == b'/' || bytes[2] == b'\\');
    let dot_rel = s.starts_with("./");
    if s.contains(';') || (!drive && !s.starts_with('/') && !dot_rel) {
        return None;
    }
    let (mut separators, mut last, mut prev_sep) = (0usize, 0usize, false);
    for (i, &b) in bytes.iter().enumerate() {
        if b <= 0x20 || b == 0x7F || (b == b':' && !(drive && i == 1)) {
            return None;
        }
        let sep = b == b'/' || b == b'\\';
        if sep && prev_sep {
            return None;
        }
        if sep {
            separators += 1;
            last = i;
        }
        prev_sep = sep;
    }
    let (dir, basename) = s.split_at(last);
    let basename = &basename[1..];
    let suffix = [b".as".as_slice(), b".mxml".as_slice(), b".fxg".as_slice()]
        .iter()
        .any(|suf| {
            basename.len() > suf.len()
                && basename.as_bytes()[basename.len() - suf.len()..].eq_ignore_ascii_case(suf)
        });
    ((separators >= 2 || dot_rel) && !basename.is_empty() && !basename.starts_with('.') && suffix)
        .then_some((dir, basename))
}

fn is_absolute_dir(dir: &str) -> bool {
    if dir.len() > 1 && dir.starts_with('/') {
        return true;
    }
    // Windows drive prefix, e.g. `C:/work` or `C:\work`.
    let b = dir.as_bytes();
    b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'/' || b[2] == b'\\')
}

/// Normalize one debug-file string: directory (the compiling temp
/// workdir) becomes `<WORKDIR>`. Reconstruction suffixes (relative
/// segments + basename) stay verbatim; a plain absolutized source
/// path ([`plain_debug_path_split`]) becomes `<WORKDIR>;;<basename>`
/// (the flat token), so it diverges from a relative-form blessed
/// hash until reblessed. Non-matching strings are unchanged.
#[must_use]
pub(crate) fn normalize_debug_path(s: &str) -> Cow<'_, str> {
    if let Some((_, suffix)) = debug_path_split(s) {
        return Cow::Owned(format!("<WORKDIR>;{suffix}"));
    }
    match plain_debug_path_split(s) {
        Some((_, basename)) => Cow::Owned(format!("<WORKDIR>;;{basename}")),
        None => Cow::Borrowed(s),
    }
}

/// Byte form of [`normalize_debug_path`]: valid UTF-8 in a masked
/// shape is masked; anything else (binary strings, plain relative
/// names, non-source absolute paths) is unchanged. Python twin mirrors.
#[must_use]
pub(crate) fn normalize_debug_path_bytes(bytes: &[u8]) -> Cow<'_, [u8]> {
    let Ok(s) = std::str::from_utf8(bytes) else {
        return Cow::Borrowed(bytes);
    };
    match normalize_debug_path(s) {
        Cow::Owned(masked) => Cow::Owned(masked.into_bytes()),
        Cow::Borrowed(_) => Cow::Borrowed(bytes),
    }
}

fn embed_name_boundary(next: Option<char>) -> bool {
    matches!(
        next,
        None | Some(
            '.' | '"' | '\'' | ':' | ',' | ')' | ']' | ' ' | '\t' | '\n' | '\r' | '\u{b}' | '\u{c}'
        )
    )
}

/// Mask `size="…"` / `optimizedsize="…"` digit values to `"<SIZE>"` on
/// `<script>…</script>` blocks containing `<HASH>` (the generated wrapper's
/// source embeds the draw digits, so its sizes vary with digit count);
/// every other script keeps its exact sizes. Mirrors the Python bless-side
/// block rule (`canon_link`): one leading whitespace char becomes one space.
pub(crate) fn mask_script_sizes(s: &str) -> String {
    const OPEN: &str = "<script";
    const CLOSE: &str = "</script>";
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(start) = rest.find(OPEN) {
        // `<scripts>` (container) is not a block: require a boundary char.
        let after = rest[start + OPEN.len()..].chars().next();
        if !matches!(after, Some(' ' | '>' | '\t' | '\n' | '\r')) {
            out.push_str(&rest[..=start]);
            rest = &rest[start + 1..];
            continue;
        }
        let Some(end_rel) = rest[start..].find(CLOSE) else {
            break;
        };
        let end = start + end_rel + CLOSE.len();
        let block = &rest[start..end];
        out.push_str(&rest[..start]);
        if block.contains("<HASH>") {
            out.push_str(&mask_script_size_attrs(block));
        } else {
            out.push_str(block);
        }
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

fn mask_script_size_attrs(block: &str) -> String {
    let bytes = block.as_bytes();
    let mut out = String::with_capacity(block.len());
    let mut i = 0;
    while i < bytes.len() {
        if matches!(bytes[i], b' ' | b'\t' | b'\n' | b'\r' | 0x0B | 0x0C) {
            let tail = &block[i + 1..];
            let attr = if tail.starts_with("optimizedsize=\"") {
                Some("optimizedsize")
            } else if tail.starts_with("size=\"") {
                Some("size")
            } else {
                None
            };
            if let Some(attr) = attr {
                let digits_start = i + 1 + attr.len() + 2;
                let mut j = digits_start;
                while j < bytes.len() && bytes[j].is_ascii_digit() {
                    j += 1;
                }
                if j > digits_start && bytes.get(j) == Some(&b'"') {
                    out.push(' ');
                    out.push_str(attr);
                    out.push_str("=\"<SIZE>\"");
                    i = j + 1;
                    continue;
                }
            }
        }
        let ch_len = block[i..].chars().next().map_or(1, char::len_utf8);
        out.push_str(&block[i..i + ch_len]);
        i += ch_len;
    }
    out
}
