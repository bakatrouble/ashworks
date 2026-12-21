//! Corpus round-trip: formatting is idempotent, and the formatted
//! text re-parses to the same AST (span-normalized Debug) and the
//! same token-kind stream as the original. Files the parser rejects
//! must be refused with exactly `parse()`'s first diagnostic.
//!
//! Corpus: the committed fabricated AS3 cases under
//! `tests/fabricated/as3` (122 `.as` files).

use ash_asc_parser::lexer::tokenize;
use ash_asc_parser::parser::{parse, parse_all};
use ash_format::{FormatOptions, format_source};
use ash_lint::FormatError;
use std::path::{Path, PathBuf};

/// Erase `Span { offset: …, len: …, line: …, column: … }` and
/// `XmlRange { start: …, … }` payloads so two parses of
/// differently-laid-out sources compare by structure.
fn normalize_spans(debug: &str) -> String {
    fn erase_once(text: &str, marker: &str, label: &str) -> String {
        let mut out = String::with_capacity(text.len());
        let mut rest = text;
        while let Some(idx) = rest.find(marker) {
            out.push_str(&rest[..idx]);
            out.push_str(label);
            let Some(end) = rest[idx..].find('}') else {
                out.push_str(&rest[idx + marker.len()..]);
                return out;
            };
            rest = &rest[idx + end + 1..];
        }
        out.push_str(rest);
        out
    }
    erase_once(
        &erase_once(debug, "Span {", "Span"),
        "XmlRange {",
        "XmlRange",
    )
}

fn corpus_files() -> Vec<PathBuf> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
        paths.sort();
        for path in paths {
            if path.is_dir() {
                walk(&path, out);
            } else if path.extension().is_some_and(|ext| ext == "as") {
                out.push(path);
            }
        }
    }
    let root = golden_harness::corpus::manifest_dir().join("../../tests/fabricated/as3");
    let mut files = Vec::new();
    walk(&root, &mut files);
    files
}

#[test]
fn corpus_round_trip() {
    let opts = FormatOptions::default();
    let files = corpus_files();
    assert!(files.len() >= 100, "corpus shrank: {} files", files.len());
    let mut parsed = 0usize;
    let mut refused = 0usize;
    for path in &files {
        let src = std::fs::read_to_string(path).unwrap();
        let name = path.display();
        match parse(&src) {
            Ok(program) => {
                parsed += 1;
                let formatted = format_source(&src, &opts)
                    .unwrap_or_else(|e| panic!("{name}: format failed: {e:?}"));
                assert_eq!(
                    format_source(&formatted, &opts).unwrap(),
                    formatted,
                    "{name}: not idempotent"
                );
                // Same AST, modulo spans.
                let reparsed = parse(&formatted)
                    .unwrap_or_else(|e| panic!("{name}: formatted does not parse: {e}"));
                assert_eq!(
                    normalize_spans(&format!("{reparsed:?}")),
                    normalize_spans(&format!("{program:?}")),
                    "{name}: AST changed"
                );
                // Same diagnostics: both sides clean under the
                // collecting parser too.
                assert!(
                    parse_all(&formatted).is_ok(),
                    "{name}: formatted gained diagnostics"
                );
                // Same token kinds (decoded payloads; the Xml/String
                // spans inside Debug forms are normalized away).
                let kinds = |text: &str| {
                    tokenize(text)
                        .unwrap()
                        .iter()
                        .map(|t| normalize_spans(&format!("{:?}", t.kind)))
                        .collect::<Vec<_>>()
                };
                assert_eq!(kinds(&formatted), kinds(&src), "{name}: tokens changed");
            }
            Err(expected) => {
                refused += 1;
                match format_source(&src, &opts) {
                    Err(FormatError::Parse(got)) => {
                        assert_eq!(
                            (got.line, got.column, got.message.as_str()),
                            (expected.line, expected.column, expected.message.as_str()),
                            "{name}: wrong diagnostic"
                        );
                    }
                    other => panic!("{name}: expected parse refusal, got {other:?}"),
                }
            }
        }
    }
    // Guard against a parser/corpus change silently emptying the proof.
    assert!(parsed >= 100, "only {parsed} corpus files parse");
    assert!(refused >= 1, "corpus should include refusal cases");
}
