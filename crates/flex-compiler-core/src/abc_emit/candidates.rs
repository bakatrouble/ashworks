//! Candidate compiled-library `.swc` paths for the chain/interface
//! harvests in [`super`].

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// Resolved flexlib (`frameworks` dir) recorded by the CLI driver via
/// [`super::note_flexlib`] before the first emit. The reference
/// launcher passes `+flexlib=$FLEX_HOME/frameworks`, so the flexlib is
/// the same root the env candidates derive — recording it lets chain
/// discovery work when neither env var is set (direct binary
/// invocation with `--flexlib`). Env roots keep precedence (they are
/// consulted first); the recorded root is appended after them.
static FLEXLIB_ROOT: OnceLock<PathBuf> = OnceLock::new();

/// Record the resolved flexlib for chain candidate discovery
/// (first call wins; the chain harvest is a process-wide cache loaded
/// lazily at the first emit).
pub(super) fn note_flexlib(frameworks_dir: &Path) {
    let _ = FLEXLIB_ROOT.set(frameworks_dir.to_path_buf());
}

fn noted_root() -> Option<&'static Path> {
    FLEXLIB_ROOT.get().map(PathBuf::as_path)
}

/// Configured target player (`-target-player` or the resolved config
/// value) recorded by the driver before the first emit. Its
/// `playerglobal.swc` is the preferred chain source.
static TARGET_PLAYER: OnceLock<String> = OnceLock::new();

/// Record the target player version (first call wins).
pub(super) fn note_target_player(version: &str) {
    let _ = TARGET_PLAYER.set(version.to_string());
}

/// Version directory name of a `player/{version}/playerglobal.swc` path.
fn player_dir_name(path: &Path) -> &str {
    path.parent()
        .and_then(Path::file_name)
        .and_then(|name| name.to_str())
        .unwrap_or("")
}

/// Order versioned `playerglobal.swc` candidates: the `target` version
/// first, then the rest by descending version-directory name. Pure, so the
/// order is testable without the process-wide target recording.
pub fn order_player_versions(versioned: &mut [PathBuf], target: Option<&str>) {
    versioned.sort_by(|a, b| {
        let (va, vb) = (player_dir_name(a), player_dir_name(b));
        (Some(va) != target)
            .cmp(&(Some(vb) != target))
            .then_with(|| vb.cmp(va))
    });
}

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
    if let Some(flexlib) = noted_root() {
        // After the env roots: precedence preserved when both resolve.
        roots.push(flexlib.join("libs/player"));
    }
    // The env roots and the noted flexlib root usually name the same
    // directory (`PLAYERGLOBAL_HOME`, `FLEX_HOME/frameworks/libs/player`
    // and `{flexlib}/libs/player`): scan each distinct root once
    // (first occurrence wins, precedence unchanged).
    let mut unique_roots: Vec<PathBuf> = Vec::new();
    for root in roots {
        if !unique_roots.contains(&root) {
            unique_roots.push(root);
        }
    }
    let mut out = Vec::new();
    for root in unique_roots {
        if root.is_file() {
            out.push(root);
            continue;
        }
        let direct = root.join("playerglobal.swc");
        if direct.is_file() {
            out.push(direct);
        }
        // Versioned layouts (`player/{version}/playerglobal.swc`): the
        // configured target player first (reference `CompilerSwcContext`
        // seeds `libs/player/{target}`), then the rest in descending
        // version-name order so a run without a recorded target stays
        // deterministic. On a superclass conflict the first entry wins.
        let mut versioned: Vec<PathBuf> = Vec::new();
        if let Ok(entries) = std::fs::read_dir(&root) {
            for entry in entries.filter_map(Result::ok) {
                let candidate = entry.path().join("playerglobal.swc");
                if candidate.is_file() {
                    versioned.push(candidate);
                }
            }
        }
        order_player_versions(&mut versioned, TARGET_PLAYER.get().map(String::as_str));
        out.extend(versioned);
    }
    out
}

/// Framework `.swc` paths under the libs directory holding playerglobal
/// (`frameworks/libs/*.swc` plus `frameworks/libs/mx/*.swc` — the
/// reference config's `<library-path>` lists both `libs` and `libs/mx`
/// (`frameworks/flex-config.xml:80-85`), and the mx halo classes
/// (`mx.core:Application`, `mx.containers:*`, …) live only in
/// `libs/mx/mx.swc`), sorted for determinism.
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
    if let Some(flexlib) = noted_root() {
        dirs.push(flexlib.join("libs"));
    }
    // `libs/mx` sibling scan (see the doc comment): same `.swc` filter,
    // appended after each libs dir's own entries in sorted order below.
    let mx_dirs: Vec<PathBuf> = dirs.iter().map(|dir| dir.join("mx")).collect();
    dirs.extend(mx_dirs);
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
