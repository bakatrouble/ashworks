// SPDX-License-Identifier: LGPL-3.0-or-later
//! Comment-shape source scan: walks every `.rs` file
//! under `crates/`, `bin/` and `test/` with `syn`
//! (parse validation) and fails on damaged own-line
//! comments:
//!
//! - `mid-marker`: a comment whose text still contains
//!   a second doc-comment marker after its own leading
//!   marker (a second marker pasted mid-line by a
//!   text-level edit that merged two comment lines).
//! - `odd-backticks`: a contiguous comment block whose
//!   backticks do not pair up (a code span lost its
//!   closing backtick when a line was removed).
//! - `task-id`: a comment mentioning a board task id
//!   (`FLEX-<digits>`); comments carry the technical
//!   content only, never the tracking id.
//!
//! Violations fail with `pattern file:line`. There is
//! no allowlist: the tree is clean, and a hit means a
//! comment was damaged (or a task id reintroduced) and
//! must be rewritten as a sentence, not patched over.
//! Trailing comments after code are out of scope: the
//! damaged class is own-line doc/module comments, and
//! excluding trailing text keeps string literals that
//! contain `//` from reading as comment starts.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

/// Locates the workspace root by walking ancestors of
/// the test executable / cwd looking for
/// `crates/ffdec-lib/src`.
fn workspace_root() -> PathBuf {
    if let Ok(dir) = std::env::var("FLEX_WORKSPACE_ROOT") {
        return PathBuf::from(dir);
    }
    let mut starts: Vec<PathBuf> = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        starts.push(exe);
    }
    if let Ok(cwd) = std::env::current_dir() {
        starts.push(cwd);
    }
    for start in starts {
        let mut dir = Some(start.as_path());
        while let Some(d) = dir {
            if d.join("crates/decompiler/lib/src").is_dir() {
                return d.to_path_buf();
            }
            dir = d.parent();
        }
    }
    panic!("could not locate workspace root from exe/cwd ancestors");
}

fn rust_files(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).expect("read dir").flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|e| e == "rs") {
                out.push(path);
            }
        }
    }
    out.sort();
    out
}

fn rel(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .expect("file under workspace root")
        .to_string_lossy()
        .replace('\\', "/")
}

/// Text of an own-line comment after its leading
/// comment marker, or `None` when the line does not
/// start a comment.
fn comment_body(line: &str) -> Option<&str> {
    let trimmed = line.trim_start();
    if !trimmed.starts_with("//") {
        return None;
    }
    let rest = trimmed.trim_start_matches('/');
    let rest = rest.strip_prefix('!').unwrap_or(rest);
    Some(rest.strip_prefix(' ').unwrap_or(rest))
}

/// Whether the text carries a task id (`FLEX-<digits>`).
fn has_task_id(body: &str) -> bool {
    body.match_indices("FLEX-").any(|(i, _)| {
        body[i + "FLEX-".len()..]
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_digit())
    })
}

fn scan() -> Vec<(String, String, usize)> {
    let ws = workspace_root();
    let mut violations = Vec::new();
    for base in ["crates", "bin", "test"] {
        for path in rust_files(&ws.join(base)) {
            let file = rel(&ws, &path);
            let text = std::fs::read_to_string(&path).expect("read source file");
            syn::parse_file(&text).unwrap_or_else(|e| panic!("parse {}: {e}", path.display()));
            let mut block_start: Option<usize> = None;
            let mut backticks = 0usize;
            for (idx, line) in text.lines().enumerate() {
                let line_no = idx + 1;
                let Some(body) = comment_body(line) else {
                    if backticks % 2 == 1
                        && let Some(start) = block_start
                    {
                        violations.push(("odd-backticks".to_string(), file.clone(), start));
                    }
                    block_start = None;
                    backticks = 0;
                    continue;
                };
                if block_start.is_none() {
                    block_start = Some(line_no);
                }
                backticks += line.matches('`').count();
                if body.contains("///") || body.contains("//!") {
                    violations.push(("mid-marker".to_string(), file.clone(), line_no));
                }
                if has_task_id(body) {
                    violations.push(("task-id".to_string(), file.clone(), line_no));
                }
            }
            if backticks % 2 == 1
                && let Some(start) = block_start
            {
                violations.push(("odd-backticks".to_string(), file.clone(), start));
            }
        }
    }
    violations.sort();
    violations
}

#[test]
fn comment_scan_is_clean() {
    let violations = scan();
    let mut listing = String::new();
    for (pattern, file, line) in violations.iter().take(40) {
        let _ = writeln!(listing, "  {pattern} {file}:{line}");
    }
    assert!(
        violations.is_empty(),
        "damaged comments (pattern file:line):\n{listing}"
    );
}
