//! Source-path overlap warning (`SourcePathBase.ClasspathOverlap`).
//!
//! Mirrors `SourcePath.addPathElements` (`SourcePath.java:290-323`) +
//! `FileUtil.isSubdirectoryOf(File, List)` (`FileUtil.java:521-536`,
//! via the shared `flex_compiler_core::is_subdirectory_of_index`) +
//! `checkValidPackageName` (`SourcePath.java:325-340`): only existing
//! directories participate, only the first overlap warns, and the
//! longer-minus-shorter remainder must split into valid identifiers.
//!
//! Input-form note: Java compares the raw `pathFile.toString()`
//! (`FileUtil.java:523`) because expanded class-path names are already
//! absolute when they reach `addPathElements` (the blessed warning
//! prints absolute `cpath`/`directory`, `:296,305,315`). Rust staging
//! keeps config entries verbatim (possibly relative), so both sides
//! are fed in canonical absolute form — the form Java's names already
//! have — which reproduces the reference predicate and warning text
//! for the entry shapes the CLI produces.

use std::path::{Path, PathBuf};

/// First source-path overlap warning, if any (`SourcePathBase.ClasspathOverlap`:
/// `Source path entry, '${cpath}', is a subdirectory of source path entry,
/// '${directory}'.`, a warning — exit 0).
///
/// `dirs[0]` is the auto-added application parent
/// (`staging::paths::source_path_dirs` puts it first). Java adds it
/// *unchecked* — and only when it is not already a subdirectory of a
/// declared entry (`addApplicationParentToSourcePath`,
/// `SourcePath.java:277-288`, `isSubdirectoryOf(String, …)` one-way
/// check) — then checks each declared entry against the accumulated
/// list (`addPathElements`, `:290-323`). Mirroring that sequence
/// keeps an explicit ancestor entry (e.g. `-source-path+=.`) from
/// warning against the parent it already covers.
#[must_use]
pub fn source_path_overlap_warning(dirs: &[String]) -> Option<String> {
    let mut seen: Vec<String> = Vec::new();
    for (index, dir) in dirs.iter().enumerate() {
        if !Path::new(dir).is_dir() {
            continue;
        }
        let canon = canonical_display(dir);
        if index == 0 {
            // Application parent: added unchecked unless a declared
            // entry already covers it.
            let covered = flex_compiler_core::is_subdirectory_of_str_index(
                &canon,
                &dirs[1..]
                    .iter()
                    .map(|d| canonical_display(d))
                    .collect::<Vec<_>>(),
            )
            .is_some();
            if !covered {
                seen.push(canon);
            }
            continue;
        }
        if let Some(found) = flex_compiler_core::is_subdirectory_of_index(&canon, &seen)
            && valid_package_remainder(&canon, &seen[found])
        {
            return Some(format!(
                "Warning: Source path entry, '{canon}', is a subdirectory of source path entry, '{}'.",
                seen[found]
            ));
        }
        seen.push(canon);
    }
    None
}

/// Canonical absolute form (symlinks resolved like
/// `FileUtil.getCanonicalFile`, `FileUtil.java:346-356`; falls back to
/// a cwd-joined absolute path).
fn canonical_display(path: &str) -> String {
    let p = Path::new(path);
    std::fs::canonicalize(p).map_or_else(
        |_| {
            if p.is_absolute() {
                path.to_string()
            } else {
                std::env::current_dir()
                    .unwrap_or_else(|_| PathBuf::from("."))
                    .join(p)
                    .to_string_lossy()
                    .into_owned()
            }
        },
        |c| c.to_string_lossy().into_owned(),
    )
}

/// `SourcePath.checkValidPackageName` (`SourcePath.java:325-340`):
/// equal paths pass; otherwise the longer string minus the shorter's
/// length must tokenize (on the separator) into valid AS3 identifiers
/// — an empty remainder (parallel strings) passes vacuously.
fn valid_package_remainder(path1: &str, path2: &str) -> bool {
    if path1 == path2 {
        return true;
    }
    let (longer, shorter) = if path1.len() > path2.len() {
        (path1, path2)
    } else {
        (path2, path1)
    };
    let Some(remainder) = longer.get(shorter.len()..) else {
        return false;
    };
    remainder
        .split(['/', '\\'])
        .filter(|piece| !piece.is_empty())
        .all(is_valid_identifier)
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
