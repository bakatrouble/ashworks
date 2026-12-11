//! Source-path overlap warning (`SourcePathBase.ClasspathOverlap`).
//!
//! Mirrors `SourcePath.addPathElements` + `FileUtil.isSubdirectoryOf` +
//! `checkValidPackageName`: only existing directories participate, only the
//! first overlap warns, and the remainder must split into valid identifiers.

use std::path::{Path, PathBuf};

/// First source-path overlap warning, if any (`SourcePathBase.ClasspathOverlap`:
/// `Source path entry, '${cpath}', is a subdirectory of source path entry,
/// '${directory}'.`, a warning — exit 0).
///
/// Mirrors `SourcePath.addPathElements` exactly: only existing directories
/// participate, only the first overlap warns, the parent-directory guard and
/// the valid-identifier remainder check both apply, and both sides display
/// absolute. At most one warning per compile.
#[must_use]
pub fn source_path_overlap_warning(dirs: &[String]) -> Option<String> {
    let mut seen: Vec<(String, String)> = Vec::new();
    for dir in dirs {
        let path = Path::new(dir);
        if !path.is_dir() {
            continue;
        }
        let (canon, display) = canonical_display(path);
        let mut hit: Option<(String, String)> = None;
        for (prev_canon, prev_display) in &seen {
            if is_subdirectory_of(&canon, prev_canon) && valid_package_remainder(&canon, prev_canon)
            {
                hit = Some((display.clone(), prev_display.clone()));
                break;
            }
        }
        if let Some((cpath, directory)) = hit {
            return Some(format!(
                "Warning: Source path entry, '{cpath}', is a subdirectory of source path entry, '{directory}'."
            ));
        }
        seen.push((canon, display));
    }
    None
}

/// Canonical absolute form for overlap comparison (symlinks resolved like
/// `FileUtil.getCanonicalFile`; falls back to a normalized absolute path).
fn canonical_display(path: &Path) -> (String, String) {
    let abs = std::fs::canonicalize(path).unwrap_or_else(|_| join_cwd(path));
    let text = abs.to_string_lossy().into_owned();
    (text.clone(), text)
}

/// Join a relative path onto the working directory (absolute passes
/// through); the canonicalize fallback when the entry vanishes mid-scan.
fn join_cwd(path: &Path) -> PathBuf {
    if path.is_absolute() {
        return path.to_path_buf();
    }
    std::env::current_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join(path)
}

/// `FileUtil.isSubdirectoryOf(File, List)`: different parents and a plain
/// string-prefix either way (no separator check — Java compares raw
/// prefixes; the identifier gate below filters the false positives).
fn is_subdirectory_of(canon: &str, prev: &str) -> bool {
    let parent_of = |p: &str| {
        Path::new(p)
            .parent()
            .map_or_else(String::new, |parent| parent.to_string_lossy().into_owned())
    };
    if parent_of(canon) == parent_of(prev) {
        return false;
    }
    (canon.len() > prev.len() && canon.starts_with(prev))
        || (prev.len() > canon.len() && prev.starts_with(canon))
}

/// `SourcePath.checkValidPackageName`: the longer-minus-shorter remainder
/// must split into valid AS3 identifiers (leading separators tolerated,
/// like `StringTokenizer` on the file separator).
fn valid_package_remainder(canon: &str, prev: &str) -> bool {
    if canon == prev {
        return true;
    }
    let remainder = if canon.len() > prev.len() {
        &canon[prev.len()..]
    } else {
        &prev[canon.len()..]
    };
    let mut pieces = 0;
    for piece in remainder.split(['/', '\\']) {
        if piece.is_empty() {
            continue;
        }
        pieces += 1;
        if !is_valid_identifier(piece) {
            return false;
        }
    }
    pieces > 0
}

/// `TextParser.isValidIdentifier`: letter/`_`/`$` first, then alphanumerics.
fn is_valid_identifier(piece: &str) -> bool {
    let mut chars = piece.chars();
    match chars.next() {
        Some(first) if first.is_ascii_alphabetic() || first == '_' || first == '$' => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$')
}
