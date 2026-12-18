//! Committed-corpus differential for `format_mxml`
//! (FLEX-74 follow-up 13; FU17 Script formatting): every
//! committed `.mxml` either formats idempotently (Script
//! count preserved; gated Script/Metadata content formatted
//! stably), or is refused at the XML parse gate (proven by
//! re-parsing in the test). Enumeration floor asserted like
//! the AS corpus.

use std::path::{Path, PathBuf};

use flex_sdk_cli::asformat::{FormatOptions, format_mxml};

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
            } else if path.extension().is_some_and(|ext| ext == "mxml") {
                out.push(path);
            }
        }
    }
    out.sort();
    out
}

/// Raw source slices of every `Script`-local-name element.
fn script_slices(src: &str) -> Vec<String> {
    let Ok(doc) = roxmltree::Document::parse(src) else {
        return Vec::new();
    };
    let mut slices: Vec<String> = doc
        .descendants()
        .filter(|n| n.is_element() && n.tag_name().name() == "Script")
        .map(|n| src[n.range()].to_string())
        .collect();
    slices.sort();
    slices
}

#[test]
fn mxml_corpus_formats_idempotently_with_scripts_formatted_stably() {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let root = manifest.join("../..").canonicalize().expect("repo root");
    let files = corpus_files(&root);
    assert!(
        files.len() >= 400,
        "mxml corpus enumeration collapsed: {} files",
        files.len()
    );
    let opts = FormatOptions::default();
    let mut formatted = 0usize;
    let mut scripts_formatted = 0usize;
    let mut refused_parse_gate = 0usize;
    let mut problems: Vec<String> = Vec::new();
    for file in &files {
        let Ok(src) = std::fs::read_to_string(file) else {
            continue;
        };
        match format_mxml(&src, &opts) {
            Ok(out) => {
                formatted += 1;
                let again = format_mxml(&out, &opts);
                match again {
                    Ok(again) if again == out => {}
                    Ok(_) => problems.push(format!("{}: not idempotent", file.display())),
                    Err(e) => problems.push(format!("{}: reformat refused: {e}", file.display())),
                }
                if script_slices(&src).len() != script_slices(&out).len() {
                    problems.push(format!("{}: Script element count changed", file.display()));
                }
                if script_slices(&src) != script_slices(&out) {
                    scripts_formatted += 1;
                }
            }
            Err(e) => {
                // Refusal is legitimate only at the XML parse gate.
                if roxmltree::Document::parse(&src).is_ok() {
                    problems.push(format!(
                        "{}: refused though XML parses: {e}",
                        file.display()
                    ));
                } else {
                    refused_parse_gate += 1;
                }
            }
        }
    }
    eprintln!(
        "mxml corpus: {} files, {} formatted ({} with formatted Scripts), {} refused-parse-gate, {} problems",
        files.len(),
        formatted,
        scripts_formatted,
        refused_parse_gate,
        problems.len()
    );
    assert!(
        problems.is_empty(),
        "{} problems:\n{}",
        problems.len(),
        problems
            .iter()
            .take(20)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
}
