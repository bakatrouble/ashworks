//! Source discovery for `-doc-sources` (and `-source-path` roots
//! when classes/namespaces select without doc-sources): recursive
//! `.as`/`.mxml` walk, sorted/deduped for deterministic output.

use std::path::{Path, PathBuf};

/// Collect `.as`/`.mxml` files under each root (a root may itself be
/// a file), skipping `-exclude-sources` paths. Missing roots are
/// reported as errors; other files are ignored.
pub fn collect_files(roots: &[String], excludes: &[String]) -> (Vec<PathBuf>, Vec<String>) {
    let exclude_paths: Vec<PathBuf> = excludes.iter().map(PathBuf::from).collect();
    let mut files = Vec::new();
    let mut errors = Vec::new();
    for root in roots {
        let path = PathBuf::from(root);
        if is_excluded(&path, &exclude_paths) {
            continue;
        }
        match std::fs::metadata(&path) {
            Ok(meta) if meta.is_dir() => walk_dir(&path, &exclude_paths, &mut files),
            Ok(_) => {
                if is_source(&path) {
                    files.push(path);
                }
            }
            Err(e) => errors.push(format!("{}: {e}", path.display())),
        }
    }
    files.sort();
    files.dedup();
    (files, errors)
}

fn is_source(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("as") || ext.eq_ignore_ascii_case("mxml"))
}

fn is_excluded(path: &Path, excludes: &[PathBuf]) -> bool {
    let normalized = normalize(path);
    excludes.iter().any(|ex| {
        let ex = normalize(ex);
        normalized == ex || normalized.starts_with(&ex)
    })
}

fn normalize(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

fn walk_dir(dir: &Path, excludes: &[PathBuf], out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).collect();
    paths.sort();
    for path in paths {
        if is_excluded(&path, excludes) {
            continue;
        }
        if path.is_dir() {
            walk_dir(&path, excludes, out);
        } else if is_source(&path) {
            out.push(path);
        }
    }
}
