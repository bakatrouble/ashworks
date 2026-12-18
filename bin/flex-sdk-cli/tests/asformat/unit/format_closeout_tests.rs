//! FU19 closeout: `FormatOptions` defaults pin (Royale
//! `FormatterSettings` transcription, with the documented
//! `insert-final-newline` port divergence) and whole-corpus
//! stability — format twice ⇒ byte-identical, output still
//! parses (the reformat is the parse proof), and lint
//! findings under the default rule set are multiset-stable
//! across formatting (positions may move; rule counts must
//! not). Parse-failure is its own multiset class.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use flex_sdk_cli::asformat::{
    FormatOptions, LintOptions, Semicolons, format_mxml, format_source, lint_mxml_source,
    lint_source,
};

#[test]
fn format_options_defaults_pin() {
    // Transcribed from Royale develop `FormatterSettings`
    // (tabSize=4, insertSpaces=false, insertFinalNewLine=
    // false, maxPreserveNewLines=2, semicolons=INSERT) and
    // the FU18 spacing defaults. ONE deliberate divergence:
    // `insert_final_newline` defaults true in the port
    // (slice-1 behavior, documented in formatter-linter.md
    // §6 FU15) where Royale defaults false. Pinned, not
    // changed, in this closeout.
    let o = FormatOptions::default();
    assert!(!o.use_spaces);
    assert_eq!(o.tab_size, 4);
    assert_eq!(o.max_blank_lines, 2);
    assert!(o.insert_final_newline); // port divergence (Royale: false)
    assert_eq!(o.semicolons, Semicolons::Insert);
    assert!(o.insert_space_after_for_semicolon);
    assert!(o.insert_space_after_control_flow_keywords);
    assert!(!o.insert_space_after_anonymous_function_keyword);
    assert!(o.insert_space_after_comma);
    assert!(o.mxml_indent_cdata);
}

fn corpus_files(root: &Path, ext: &str) -> Vec<PathBuf> {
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
            } else if path.extension().is_some_and(|e| e == ext) {
                out.push(path);
            }
        }
    }
    out.sort();
    out
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("repo root")
}

fn multiset(diags: Vec<flex_sdk_cli::asformat::Diagnostic>) -> BTreeMap<String, usize> {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for d in diags {
        let key = d
            .rule
            .map_or_else(|| "<none>".to_string(), |r| r.name().to_string());
        *counts.entry(key).or_default() += 1;
    }
    counts
}

fn lint_multiset_as(src: &str) -> BTreeMap<String, usize> {
    match lint_source(src, &LintOptions::default()) {
        Ok(diags) => multiset(diags),
        Err(_) => BTreeMap::from([("<parse-failure>".to_string(), 1)]),
    }
}

fn lint_multiset_mxml(src: &str) -> BTreeMap<String, usize> {
    match lint_mxml_source(src, &LintOptions::default()) {
        Ok(diags) => multiset(diags),
        Err(_) => BTreeMap::from([("<parse-failure>".to_string(), 1)]),
    }
}

#[test]
fn whole_corpus_as_formatting_is_stable() {
    let files = corpus_files(&repo_root(), "as");
    assert!(
        files.len() >= 1000,
        "as corpus enumeration collapsed: {} files",
        files.len()
    );
    let opts = FormatOptions::default();
    let (mut formatted, mut changed, mut refused) = (0usize, 0usize, 0usize);
    let mut problems: Vec<String> = Vec::new();
    for file in &files {
        let Ok(src) = std::fs::read_to_string(file) else {
            continue;
        };
        let Ok(once) = format_source(&src, &opts) else {
            refused += 1;
            continue;
        };
        formatted += 1;
        if once != src {
            changed += 1;
        }
        match format_source(&once, &opts) {
            Ok(again) if again == once => {}
            Ok(_) => problems.push(format!("{}: not idempotent", file.display())),
            Err(e) => problems.push(format!("{}: reformat refused: {e}", file.display())),
        }
        if lint_multiset_as(&src) != lint_multiset_as(&once) {
            problems.push(format!(
                "{}: lint multiset changed across formatting",
                file.display()
            ));
        }
    }
    eprintln!(
        "FU19 AS corpus: {} files, {} formatted ({} changed), {} refused, {} problems",
        files.len(),
        formatted,
        changed,
        refused,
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

#[test]
fn whole_corpus_mxml_formatting_is_stable() {
    let files = corpus_files(&repo_root(), "mxml");
    assert!(
        files.len() >= 400,
        "mxml corpus enumeration collapsed: {} files",
        files.len()
    );
    let opts = FormatOptions::default();
    let (mut formatted, mut changed, mut refused) = (0usize, 0usize, 0usize);
    let mut problems: Vec<String> = Vec::new();
    for file in &files {
        let Ok(src) = std::fs::read_to_string(file) else {
            continue;
        };
        let Ok(once) = format_mxml(&src, &opts) else {
            refused += 1;
            continue;
        };
        formatted += 1;
        if once != src {
            changed += 1;
        }
        match format_mxml(&once, &opts) {
            Ok(again) if again == once => {}
            Ok(_) => problems.push(format!("{}: not idempotent", file.display())),
            Err(e) => problems.push(format!("{}: reformat refused: {e}", file.display())),
        }
        if lint_multiset_mxml(&src) != lint_multiset_mxml(&once) {
            problems.push(format!(
                "{}: lint multiset changed across formatting",
                file.display()
            ));
        }
    }
    eprintln!(
        "FU19 MXML corpus: {} files, {} formatted ({} changed), {} refused, {} problems",
        files.len(),
        formatted,
        changed,
        refused,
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
