//! Corpus-scale round-trip: every committed `.as` file in the
//! repo (the same walk the `ash-format` corpus test uses) plus
//! every `.as` file in the SDK source tree
//! (`FLEX_SDK_SRC`, else the in-tree `apache-flex-sdk-4.16.1-src`
//! symlink; skipped with a note when absent). Files the parser
//! refuses are counted and reported, not asserted on; every
//! accepted file must round-trip (`parse(print(ast)) == ast`
//! modulo spans/ids) and print idempotently.

use std::path::{Path, PathBuf};

use ash_print::as3::PrintOptions;

use crate::as3::support::check;

struct Tally {
    total: usize,
    ok: usize,
    refused: usize,
    unreadable: usize,
    problems: Vec<String>,
}

impl Tally {
    fn new() -> Self {
        Self {
            total: 0,
            ok: 0,
            refused: 0,
            unreadable: 0,
            problems: Vec::new(),
        }
    }

    fn run(&mut self, files: &[PathBuf], root: &Path, label: &str) {
        let options = PrintOptions::default();
        for file in files {
            self.total += 1;
            let rel = file
                .strip_prefix(root)
                .unwrap_or(file)
                .to_string_lossy()
                .replace('\\', "/");
            let Ok(src) = std::fs::read_to_string(file) else {
                self.unreadable += 1;
                continue;
            };
            match check(&src, &options) {
                Ok(_) => self.ok += 1,
                Err(report) if report.starts_with("parse refused:") => {
                    self.refused += 1;
                    eprintln!("refused [{label}] {rel}");
                }
                Err(report) => {
                    self.problems.push(format!("[{label}] {rel}\n{report}"));
                }
            }
        }
    }
}

/// Root-anchored `.gitignore` directories plus the AS2 fixture
/// tree (AS2 dialect is not AS3 corpus), mirroring the format
/// corpus walk.
fn skipped_rel_paths(root: &Path) -> Vec<String> {
    let mut rels: Vec<String> = Vec::new();
    if let Ok(ignore) = std::fs::read_to_string(root.join(".gitignore")) {
        for line in ignore.lines() {
            let line = line.trim();
            let Some(rest) = line.strip_prefix('/') else {
                continue;
            };
            let rel = rest.strip_suffix('/').unwrap_or(rest);
            if !rel.is_empty() && !rel.contains('*') && !rels.iter().any(|r| r == rel) {
                rels.push(rel.to_string());
            }
        }
    }
    rels.push("crates/as2/tests/fixtures".to_string());
    rels
}

fn collect_as_files(root: &Path, skip_rels: &[String]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if path.is_dir() {
                let rel = path.strip_prefix(root).map_or_else(
                    |_| String::new(),
                    |r| r.to_string_lossy().replace('\\', "/"),
                );
                if name == "target"
                    || name == ".git"
                    || name == "apache-flex-sdk-4.16.1-src"
                    || skip_rels.iter().any(|s| s == &rel)
                {
                    continue;
                }
                stack.push(path);
            } else if path.extension().is_some_and(|ext| ext == "as") {
                out.push(path);
            }
        }
    }
    out.sort();
    out
}

fn collect_sdk_files(sdk_root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![sdk_root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|ext| ext == "as") {
                out.push(path);
            }
        }
    }
    out.sort();
    out
}

#[test]
fn corpus_round_trip_and_idempotence() {
    let manifest = golden_harness::corpus::manifest_dir();
    let root = manifest.join("../..").canonicalize().expect("repo root");
    let repo_files = collect_as_files(&root, &skipped_rel_paths(&root));
    assert!(
        repo_files.len() >= 1000,
        "repo corpus enumeration collapsed: {} files",
        repo_files.len()
    );
    let mut tally = Tally::new();
    tally.run(&repo_files, &root, "repo");

    let sdk_root = golden_harness::corpus::sdk_src_dir();
    let sdk_files = if sdk_root.is_dir() {
        let files = collect_sdk_files(&sdk_root);
        assert!(
            files.len() >= 1000,
            "SDK corpus enumeration collapsed: {} files",
            files.len()
        );
        tally.run(&files, &sdk_root, "sdk");
        files.len()
    } else {
        eprintln!(
            "SDK tree absent at {}; SDK corpus skipped",
            sdk_root.display()
        );
        0
    };

    eprintln!(
        "corpus: repo {} files ({} ok, {} parse-refused, {} unreadable), sdk {} files, {} problems",
        repo_files.len(),
        tally.ok,
        tally.refused,
        tally.unreadable,
        sdk_files,
        tally.problems.len()
    );
    assert!(
        tally.problems.is_empty(),
        "{} accepted files failed round-trip/idempotence:\n{}",
        tally.problems.len(),
        tally.problems.join("\n")
    );
}
