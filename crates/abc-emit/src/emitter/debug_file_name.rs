//! `DebugFile` operand construction (extracted from `debug_info.rs`
//! for the layout cap; behavior unchanged).

/// Lexical path normalization: `.` dropped, `..` resolved against
/// the preceding component without touching the filesystem.
fn lexical_normalize(path: &std::path::Path) -> std::path::PathBuf {
    use std::path::Component;
    let mut out = std::path::PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => match out.components().next_back() {
                Some(Component::Normal(_)) => {
                    out.pop();
                }
                _ if out.as_os_str().is_empty() => out.push(part.as_os_str()),
                _ => {}
            },
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// `DebugFile` operand: the plain source path — absolutized, `.`
/// components dropped, then cwd-relativized (`./…`) when under the
/// working directory (FLEX-8 reproducible naming below). The
/// reference `BytecodeEmitter.DebugFile` `;;` / `;<rel>;` splice
/// (`BytecodeEmitter.java:146-174`) is not reproduced — the recorded
/// relative path (`_relative_path`, kept in the plumbing) no longer
/// reshapes the operand.
pub(super) fn build_debug_file_name(src: Option<&str>, _relative_path: Option<&str>) -> String {
    let Some(src) = src else {
        return String::new();
    };
    let path = std::path::Path::new(src);
    let abs = if path.is_absolute() {
        path.to_path_buf()
    } else {
        match std::env::current_dir() {
            Ok(cwd) => cwd.join(path),
            Err(_) => path.to_path_buf(),
        }
    };
    let abs = lexical_normalize(&abs);
    // Reproducible builds (FLEX-8): a source under the working
    // directory is named relative to it (`./…`), never with the
    // machine's absolute cwd — the same inputs compiled from a
    // different checkout path must yield identical ABC bytes. The
    // reference absolutizes (masked `ABC-DEBUG-PATH`); sources
    // outside the cwd keep their absolute form.
    let s = abs.to_string_lossy();
    match std::env::current_dir() {
        Ok(cwd) => {
            let cwd: std::path::PathBuf = cwd
                .components()
                .filter(|part| !matches!(part, std::path::Component::CurDir))
                .collect();
            let cwd = cwd.to_string_lossy();
            match s.strip_prefix(cwd.as_ref()) {
                Some(rest) if rest.starts_with('/') => format!(".{rest}"),
                _ => s.into_owned(),
            }
        }
        Err(_) => s.into_owned(),
    }
}
