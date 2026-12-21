//! Corpus-scale round-trip over the committed AS2 corpus: the
//! `ash-as2` fixture samples (`crates/as2/tests/fixtures/samples`,
//! the only committed AS2 sources in the repo — every other
//! committed `.as` tree is AS3). Files the AS2 parser refuses
//! are counted and reported, not asserted on; every accepted
//! file must round-trip (`parse(print(ast)) == ast` modulo
//! spans/ids) and print idempotently.

use std::path::PathBuf;

use ash_print::as2::PrintOptions;

use crate::as2::support::check;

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

    fn run(&mut self, files: &[PathBuf], root: &std::path::Path) {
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
                    eprintln!("refused {rel}");
                }
                Err(report) => {
                    self.problems.push(format!("{rel}\n{report}"));
                }
            }
        }
    }
}

fn collect_as_files(root: &std::path::Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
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
    let root = golden_harness::corpus::workspace_root().join("crates/as2/tests/fixtures/samples");
    let files = collect_as_files(&root);
    assert!(
        files.len() >= 100,
        "AS2 corpus enumeration collapsed: {} files",
        files.len()
    );
    let mut tally = Tally::new();
    tally.run(&files, &root);
    eprintln!(
        "corpus: {} files ({} ok, {} parse-refused, {} unreadable), {} problems",
        tally.total,
        tally.ok,
        tally.refused,
        tally.unreadable,
        tally.problems.len()
    );
    assert!(
        tally.problems.is_empty(),
        "{} accepted files failed round-trip/idempotence:\n{}",
        tally.problems.len(),
        tally.problems.join("\n")
    );
}
