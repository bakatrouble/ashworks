//! Source discovery for `-doc-sources` (and class/namespace source
//! resolution against `-source-path` roots): recursive
//! `.as`/`.mxml` walk, sorted/deduped for deterministic output.

use std::path::{Path, PathBuf};

/// A `-doc-sources` root that cannot be compiled: the reference
/// aborts on the first such root (`getVirtualFileList`,
/// `CompilerAPI.java:4463-4499`): a missing root is a
/// configuration error (`unable to open`), an explicit
/// non-source file is a compile error (`UnsupportedFileType`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DiscoverError {
    Missing(PathBuf),
    Unsupported(PathBuf),
}

/// Collect `.as`/`.mxml` files under each root (a root may itself be
/// a file), skipping `-exclude-sources` paths. Directory roots are
/// scanned for source files only; explicit file roots must be
/// `.as`/`.mxml`.
pub fn collect_files(roots: &[String], excludes: &[String]) -> (Vec<PathBuf>, Vec<DiscoverError>) {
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
                } else {
                    errors.push(DiscoverError::Unsupported(path));
                }
            }
            Err(_) => errors.push(DiscoverError::Missing(path)),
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

/// `.as`/`.mxml` file-style class names (`p/Missing.as`) are a
/// distinct reference error (`CouldNotFindFileSource`).
#[must_use]
pub fn is_file_style_class(raw: &str) -> bool {
    let ext = Path::new(raw)
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase);
    matches!(ext.as_deref(), Some("as" | "mxml"))
}

/// Split a dotted class name into `(package, leaf)`; slash and
/// backslash separators are normalized to dots (`SwcAPI.java:171`).
fn split_class_name(raw: &str) -> Option<(String, String)> {
    let dotted = raw.replace(['/', '\\'], ".");
    let dotted = dotted.trim_matches('.');
    if dotted.is_empty() {
        return None;
    }
    Some(match dotted.rfind('.') {
        Some(at) => (dotted[..at].to_string(), dotted[at + 1..].to_string()),
        None => (String::new(), dotted.to_string()),
    })
}

/// Resolve a `-doc-classes`/manifest class name to a source file:
/// `SourceList` (the explicit `-doc-sources` files, matched by file
/// name) first, then `SourcePath.findSource(packageName, leafName)`
/// (`SwcAPI.java:162-205`) over the `-source-path` roots.
#[must_use]
pub fn resolve_class_source(
    raw: &str,
    source_roots: &[String],
    explicit_files: &[PathBuf],
) -> Option<PathBuf> {
    let (package, leaf) = split_class_name(raw)?;
    for file in explicit_files {
        let stem = file.file_stem().and_then(|s| s.to_str()).unwrap_or("");
        if stem == leaf && is_source(file) {
            return Some(file.clone());
        }
    }
    let mut rel = PathBuf::new();
    if !package.is_empty() {
        for segment in package.split('.') {
            rel.push(segment);
        }
    }
    for root in source_roots {
        let root_path = Path::new(root);
        if !root_path.is_dir() {
            continue;
        }
        for ext in ["as", "mxml"] {
            let candidate = root_path.join(&rel).join(format!("{leaf}.{ext}"));
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

/// Locate a referenced class (dotted or colon form) under the
/// `-source-path` roots for dependency discovery.
#[must_use]
pub fn find_type_file(dotted: &str, source_roots: &[String]) -> Option<PathBuf> {
    let dotted = dotted.replace(':', ".");
    let dotted = dotted.trim_matches('.');
    if dotted.is_empty() {
        return None;
    }
    let mut rel = PathBuf::new();
    for segment in dotted.split('.') {
        rel.push(segment);
    }
    for root in source_roots {
        let root_path = Path::new(root);
        if !root_path.is_dir() {
            continue;
        }
        for ext in ["as", "mxml"] {
            let candidate = root_path.join(&rel).with_extension(ext);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

/// Whether `path` sits under a `-source-path` root: the reference
/// `SourcePath`/`SourceList` ownership behind the definition-count
/// check (`Source.java:246-254`, split by
/// `SourceList.calculatePathRoot`, `SourceList.java:107-120`).
/// Files outside every root are `FileSpec`-owned and exempt.
pub(crate) fn is_source_owned(path: &Path, source_roots: &[String]) -> bool {
    let absolute = absolutize(path);
    source_roots
        .iter()
        .any(|root| absolute.starts_with(absolutize(Path::new(root))))
}

fn absolutize(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| {
        if path.is_absolute() {
            path.to_path_buf()
        } else {
            std::env::current_dir().unwrap_or_default().join(path)
        }
    })
}
