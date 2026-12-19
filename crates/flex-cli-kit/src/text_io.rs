//! Small text/path helpers the legacy tools each carried
//! their own copy of (FLEX-302 deletes the duplicates):
//! OS error text without Rust's ` (os error N)` suffix (the
//! Java `IOException` message shape), and the
//! `File.getAbsolutePath` string shape (cwd-joined when
//! relative, no symlink resolution).

use std::path::{Path, PathBuf};

/// OS strerror text without Rust's ` (os error N)` suffix.
#[must_use]
pub fn io_strerror(err: &std::io::Error) -> String {
    let text = err.to_string();
    match text.rfind(" (os error ") {
        Some(idx) => text[..idx].to_string(),
        None => text,
    }
}

/// `File.getAbsolutePath` shape against an explicit `cwd`:
/// the path unchanged when absolute, else `cwd` joined (dot
/// segments normalized by the OS path join rules Java
/// applies for the common cases).
#[must_use]
pub fn absolute_path(path: &str, cwd: &Path) -> String {
    let p = Path::new(path);
    if p.is_absolute() {
        path.to_string()
    } else {
        cwd.join(p).to_string_lossy().into_owned()
    }
}

/// [`absolute_path`] against the process cwd (the `.`
/// fallback when the cwd cannot be read, matching the
/// legacy tools).
#[must_use]
pub fn absolute_path_process(path: &str) -> String {
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    absolute_path(path, &cwd)
}
