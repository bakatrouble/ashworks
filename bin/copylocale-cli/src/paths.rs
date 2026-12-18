//! Java `java.io.File` path-string semantics
//! (`UnixFileSystem.normalize` / `resolve`): normalization
//! collapses duplicate separators and `.` segments and
//! strips a trailing separator (except the root), but
//! keeps `..` segments verbatim.

/// `File(String)` normalization.
#[must_use]
pub fn normalize(path: &str) -> String {
    if path.is_empty() {
        return String::new();
    }
    let absolute = path.starts_with('/');
    let mut parts: Vec<&str> = Vec::new();
    for seg in path.split('/') {
        if seg.is_empty() || seg == "." {
            continue;
        }
        parts.push(seg);
    }
    if absolute {
        if parts.is_empty() {
            "/".to_string()
        } else {
            format!("/{}", parts.join("/"))
        }
    } else if parts.is_empty() {
        // Java: File(".").getPath() is "."; all-dot/empty
        // relative paths normalize to "." (or "" for "").
        ".".to_string()
    } else {
        parts.join("/")
    }
}

/// `new File(parent, child)` / `new File(parent, child)` on
/// strings: absolute children win; otherwise parent and
/// child join at one separator, then normalize.
#[must_use]
pub fn java_join(parent: &str, child: &str) -> String {
    if child.starts_with('/') {
        return normalize(child);
    }
    if parent.is_empty() {
        return normalize(child);
    }
    if parent.ends_with('/') {
        normalize(&format!("{parent}{child}"))
    } else {
        normalize(&format!("{parent}/{child}"))
    }
}

/// `String.substring(from)` where `from` counts UTF-16 code
/// units (Java `String.length`/`substring`). Callers here
/// guarantee `from_units` is within bounds by construction
/// (the sdk path is a strict prefix of every derived path).
#[must_use]
pub fn substring_from_utf16(s: &str, from_units: usize) -> &str {
    let mut units = 0usize;
    for (byte_idx, ch) in s.char_indices() {
        if units >= from_units {
            return &s[byte_idx..];
        }
        units += ch.len_utf16();
    }
    ""
}

/// UTF-16 unit length (`String.length()`).
#[must_use]
pub fn utf16_len(s: &str) -> usize {
    s.encode_utf16().count()
}

/// `File.getName()`: segment after the last separator of the
/// (normalized) path; `""` for the root.
#[must_use]
pub fn file_name(path: &str) -> &str {
    match path.rfind('/') {
        Some(idx) => &path[idx + 1..],
        None => path,
    }
}

/// `File.list()` names in OS listing order; `None` when the
/// directory cannot be listed (`null` in Java: missing, not
/// a directory, or unreadable).
#[must_use]
pub fn list_names(dir: &str) -> Option<Vec<String>> {
    let entries = std::fs::read_dir(dir).ok()?;
    Some(
        entries
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect(),
    )
}

/// `File.exists()` (follows symlinks).
#[must_use]
pub fn exists(path: &str) -> bool {
    std::path::Path::new(path).exists()
}

/// `File.isDirectory()` (follows symlinks).
#[must_use]
pub fn is_directory(path: &str) -> bool {
    std::path::Path::new(path).is_dir()
}
