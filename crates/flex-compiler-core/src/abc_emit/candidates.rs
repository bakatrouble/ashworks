//! Candidate compiled-library `.swc` paths for the chain/interface
//! harvests in [`super`].

use std::path::PathBuf;

/// Candidate `playerglobal.swc` paths, most relevant first.
pub(super) fn playerglobal_candidates() -> Vec<PathBuf> {
    if std::env::var("FLEX_NO_CHAINS").is_ok() {
        return Vec::new();
    }
    let mut roots = Vec::new();
    for key in ["PLAYERGLOBAL_HOME", "FLEX_HOME"] {
        if let Ok(dir) = std::env::var(key) {
            let dir = PathBuf::from(dir);
            if key == "FLEX_HOME" {
                roots.push(dir.join("frameworks/libs/player"));
            } else {
                roots.push(dir);
            }
        }
    }
    let mut out = Vec::new();
    for root in roots {
        if root.is_file() {
            out.push(root);
            continue;
        }
        let direct = root.join("playerglobal.swc");
        if direct.is_file() {
            out.push(direct);
        }
        // Versioned layouts (`player/10.2/playerglobal.swc`, ...):
        // `10.2` first (the fabricated corpus target), then the rest in
        // version order so every local hierarchy resolves identically.
        let mut versioned: Vec<PathBuf> = Vec::new();
        if let Ok(entries) = std::fs::read_dir(&root) {
            for entry in entries.filter_map(Result::ok) {
                let candidate = entry.path().join("playerglobal.swc");
                if candidate.is_file() {
                    versioned.push(candidate);
                }
            }
        }
        versioned.sort();
        // The fabricated corpus targets 10.2: prefer it when present, so
        // every local hierarchy resolves identically across machines.
        versioned.sort_by_key(|path| {
            let is_default = path
                .parent()
                .and_then(|parent| parent.file_name())
                .and_then(|name| name.to_str())
                .is_some_and(|name| name == "10.2");
            // `false` sorts first: 10.2 wins when present.
            !is_default
        });
        out.extend(versioned);
    }
    out
}

/// Framework `.swc` paths under the libs directory holding playerglobal
/// (`frameworks/libs/*.swc`), sorted for determinism.
pub(super) fn framework_lib_candidates() -> Vec<PathBuf> {
    if std::env::var("FLEX_NO_CHAINS").is_ok() {
        return Vec::new();
    }
    let mut dirs: Vec<PathBuf> = Vec::new();
    for key in ["PLAYERGLOBAL_HOME", "FLEX_HOME"] {
        if let Ok(dir) = std::env::var(key) {
            let dir = PathBuf::from(dir);
            if key == "FLEX_HOME" {
                dirs.push(dir.join("frameworks/libs"));
            } else if let Some(parent) = dir.parent() {
                // `PLAYERGLOBAL_HOME` points at `libs/player`; the
                // framework libraries sit in its parent.
                dirs.push(parent.to_path_buf());
            }
        }
    }
    let mut out = Vec::new();
    for dir in dirs {
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.filter_map(Result::ok) {
                let path = entry.path();
                if path.extension().is_some_and(|ext| ext == "swc") && path.is_file() {
                    out.push(path);
                }
            }
        }
    }
    out.sort();
    out.dedup();
    out
}
