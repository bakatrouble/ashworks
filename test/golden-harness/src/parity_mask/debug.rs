//! ABC debug-file path masks (`ABC-DEBUG-PATH`): reconstruction
//! forms and plain source paths normalize to `<WORKDIR>` tokens
//! (rules in `crate::normalize::ALLOWED_DIFFS`).

use std::borrow::Cow;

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
