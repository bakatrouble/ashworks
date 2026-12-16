//! Corpus-scale differential: genco lowering vs legacy writer
//! over every committed `.as` input in the repo (FLEX-74
//! follow-up 12). Any divergence blocks legacy retirement.
//! Paths derive from `CARGO_MANIFEST_DIR` (repo root two levels
//! up); the SDK source symlink and build targets are excluded.

use std::path::{Path, PathBuf};

use asformat_cli::{FormatOptions, format_source, format_source_legacy};

fn corpus_files(root: &Path) -> Vec<PathBuf> {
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
                if name == "target" || name == "apache-flex-sdk-4.16.1-src" || name == ".git" {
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

fn first_diff(a: &str, b: &str) -> String {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let at = a
        .iter()
        .zip(b.iter())
        .position(|(x, y)| x != y)
        .unwrap_or_else(|| a.len().min(b.len()));
    let lo = at.saturating_sub(40);
    let hi = (at + 40).min(a.len().max(b.len()));
    format!(
        "first diff at byte {at}: genco {:?} legacy {:?}",
        String::from_utf8_lossy(&a[lo..hi.min(a.len())]),
        String::from_utf8_lossy(&b[lo..hi.min(b.len())])
    )
}

#[test]
fn genco_matches_legacy_on_committed_corpus() {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let root = manifest.join("../..").canonicalize().expect("repo root");
    let files = corpus_files(&root);
    // Enumeration sanity: the committed corpus held ~1.2k .as
    // files at adoption time; a collapse means the walk broke.
    assert!(
        files.len() >= 1000,
        "corpus enumeration collapsed: {} files",
        files.len()
    );
    let option_sets: [(&str, FormatOptions); 2] = [
        ("default", FormatOptions::default()),
        (
            "spaces4",
            FormatOptions {
                use_spaces: true,
                tab_size: 4,
                ..FormatOptions::default()
            },
        ),
    ];
    let mut compared = 0usize;
    let mut refused = 0usize;
    let mut unreadable = 0usize;
    let mut divergences: Vec<String> = Vec::new();
    for file in &files {
        let Ok(src) = std::fs::read_to_string(file) else {
            unreadable += 1;
            continue;
        };
        for (tag, opts) in &option_sets {
            let genco = format_source(&src, opts);
            let legacy = format_source_legacy(&src, opts);
            match (&genco, &legacy) {
                (Ok(g), Ok(l)) => {
                    compared += 1;
                    if g != l {
                        divergences.push(format!(
                            "{} [{tag}] {}",
                            file.display(),
                            first_diff(g, l)
                        ));
                        continue;
                    }
                    // Idempotence through the genco path.
                    match format_source(g, opts) {
                        Ok(again) if &again == g => {}
                        Ok(_) => divergences
                            .push(format!("{} [{tag}] genco not idempotent", file.display())),
                        Err(e) => divergences.push(format!(
                            "{} [{tag}] genco reformat refused: {e}",
                            file.display()
                        )),
                    }
                }
                (Err(ge), Err(le)) if ge.to_string() == le.to_string() => {
                    refused += 1;
                }
                _ => {
                    let describe = |r: &Result<String, asformat_cli::FormatError>| match r {
                        Ok(_) => "Ok".to_string(),
                        Err(e) => e.to_string(),
                    };
                    divergences.push(format!(
                        "{} [{tag}] outcome mismatch: genco={} legacy={}",
                        file.display(),
                        describe(&genco),
                        describe(&legacy),
                    ));
                }
            }
        }
    }
    eprintln!(
        "corpus: {} files, {} compared-ok, {} refused-same, {} unreadable, {} divergences",
        files.len(),
        compared,
        refused,
        unreadable,
        divergences.len()
    );
    assert!(
        divergences.is_empty(),
        "{} divergences ({} compared ok, {} refused-same, {} unreadable, {} files):\n{}",
        divergences.len(),
        compared,
        refused,
        unreadable,
        files.len(),
        divergences
            .iter()
            .take(20)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
}
