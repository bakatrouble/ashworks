//! HIR parity + resolver gap tests (FLEX-324 phase 2):
//! `ProgramBuilder::build` output must Debug-match the Rascal
//! 0.3.6 oracle fixtures; the 46 error samples must produce the
//! same resolver messages; FLEX-324 additions (`do…while`,
//! `intrinsic`, timeline handlers) build or fail loudly as
//! designed (upstream rejects the first two and miscompiles the
//! third).

use flex_as2::{FileSystemSourceProvider, ProgramBuilder};
use std::path::{Path, PathBuf};

fn fixtures() -> PathBuf {
    super::manifest_dir().join("tests/fixtures")
}

fn collect(base: &Path, recursive: bool) -> Vec<PathBuf> {
    let mut files = vec![];
    let mut stack = vec![base.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                if recursive {
                    stack.push(path);
                }
            } else if path.extension().is_some_and(|e| e == "as") {
                files.push(path);
            }
        }
    }
    files.sort();
    files
}

fn first_diff_context(a: &str, b: &str) -> String {
    let mut i = 0;
    let (ab, bb) = (a.as_bytes(), b.as_bytes());
    while i < ab.len().min(bb.len()) && ab[i] == bb[i] {
        i += 1;
    }
    let lo = i.saturating_sub(120);
    format!(
        "first diff at byte {i}\n--- ours ---\n{}\n--- oracle ---\n{}",
        &a[lo..(i + 200).min(a.len())],
        &b[lo..(i + 200).min(b.len())]
    )
}

#[test]
fn hir_matches_rascal_oracle_on_all_samples() {
    let fixtures = fixtures();
    let mut checked = 0usize;
    // Loose scripts (upstream glob: samples/as2/**/*.as).
    for path in collect(&fixtures.join("samples/as2"), true) {
        let mut builder = ProgramBuilder::new(FileSystemSourceProvider::with_root(
            path.parent().unwrap().to_path_buf(),
        ));
        builder.add_script(path.file_name().unwrap().to_str().unwrap());
        let program = builder
            .build()
            .unwrap_or_else(|e| panic!("new builder rejected {}: {}", path.display(), e));
        let ours = format!("{program:#?}\n");
        let rel = path.strip_prefix(&fixtures).unwrap().with_extension("txt");
        let oracle_path = fixtures.join("rascal-oracle/hir").join(&rel);
        let oracle = std::fs::read_to_string(&oracle_path)
            .unwrap_or_else(|e| panic!("missing oracle {}: {e}", oracle_path.display()));
        assert!(
            ours == oracle,
            "HIR parity mismatch for {}:\n{}",
            rel.display(),
            first_diff_context(&ours, &oracle)
        );
        checked += 1;
    }
    // Classes (upstream glob: samples/as2_classes/*.as top-level).
    for path in collect(&fixtures.join("samples/as2_classes"), false) {
        let mut builder = ProgramBuilder::new(FileSystemSourceProvider::with_root(
            path.parent().unwrap().to_path_buf(),
        ));
        let stem = path
            .file_name()
            .unwrap()
            .to_str()
            .unwrap()
            .strip_suffix(".as")
            .unwrap();
        builder.add_class(stem);
        let program = builder
            .build()
            .unwrap_or_else(|e| panic!("new builder rejected {}: {}", path.display(), e));
        let ours = format!("{program:#?}\n");
        let rel = path.strip_prefix(&fixtures).unwrap().with_extension("txt");
        let oracle_path = fixtures.join("rascal-oracle/hir").join(&rel);
        let oracle = std::fs::read_to_string(&oracle_path)
            .unwrap_or_else(|e| panic!("missing oracle {}: {e}", oracle_path.display()));
        assert!(
            ours == oracle,
            "HIR parity mismatch for {}:\n{}",
            rel.display(),
            first_diff_context(&ours, &oracle)
        );
        checked += 1;
    }
    assert_eq!(checked, 54 + 7, "expected 54 as2 + 7 top-level classes");
}

#[test]
fn error_samples_produce_upstream_messages() {
    let fixtures = fixtures();
    let mut checked = 0usize;
    for path in collect(&fixtures.join("samples/as2_errors"), true) {
        let mut builder = ProgramBuilder::new(FileSystemSourceProvider::with_root(
            path.parent().unwrap().to_path_buf(),
        ));
        builder.add_script(path.file_name().unwrap().to_str().unwrap());
        let err = builder
            .build()
            .expect_err("error sample must fail to build");
        let ours: Vec<&str> = err
            .diagnostics()
            .iter()
            .map(|d| d.message.as_str())
            .collect();
        let rel = path.strip_prefix(&fixtures).unwrap().with_extension("txt");
        let oracle_path = fixtures.join("rascal-oracle/errors").join(&rel);
        let oracle_text = std::fs::read_to_string(&oracle_path)
            .unwrap_or_else(|e| panic!("missing oracle {}: {e}", oracle_path.display()));
        let oracle: Vec<&str> = oracle_text.lines().collect();
        assert_eq!(
            ours,
            oracle,
            "error messages mismatch for {}",
            rel.display()
        );
        checked += 1;
    }
    assert_eq!(checked, 46);
}

/// Write `files` (relative path → content) into a fresh temp dir
/// and return it (caller removes via the returned guard path).
fn scratch_dir(files: &[(&str, &str)]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "flex-as2-hir-test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .subsec_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    for (rel, content) in files {
        let path = dir.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, content).unwrap();
    }
    dir
}

fn build_in(dir: &Path, script: &str) -> Result<flex_as2::Program, flex_as2::Error> {
    let mut builder = ProgramBuilder::new(FileSystemSourceProvider::with_root(dir.to_path_buf()));
    builder.add_script(script);
    builder.build()
}

#[test]
fn do_while_builds_and_reaches_hir() {
    let dir = scratch_dir(&[("main.as", "var x = 0;\ndo { x++; } while (x < 3);\n")]);
    let program = build_in(&dir, "main.as").expect("do-while must build");
    let debug = format!("{program:#?}");
    assert!(debug.contains("DoWhile"), "missing DoWhile in HIR: {debug}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn timeline_handler_lowers_to_on_handler_assignment() {
    let dir = scratch_dir(&[("main.as", "onClipEvent(enterFrame) { trace(1); }\n")]);
    let program = build_in(&dir, "main.as").expect("handler must build");
    let debug = format!("{program:#?}");
    assert!(
        debug.contains("onEnterFrame"),
        "handler not lowered to onEnterFrame assignment: {debug}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn timeline_handler_unknown_event_is_loud_error() {
    let dir = scratch_dir(&[("main.as", "on(foo) { trace(1); }\n")]);
    let err = build_in(&dir, "main.as").expect_err("unknown event must fail");
    let messages: Vec<&str> = err
        .diagnostics()
        .iter()
        .map(|d| d.message.as_str())
        .collect();
    assert!(
        messages
            .iter()
            .any(|m| m.contains("Unknown timeline handler event")),
        "expected loud unknown-event diagnostic, got {messages:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn intrinsic_class_builds_as_interface() {
    let dir = scratch_dir(&[("Foo.as", "intrinsic class Foo { function bar():Void; }\n")]);
    let mut builder = ProgramBuilder::new(FileSystemSourceProvider::with_root(dir.clone()));
    builder.add_class("Foo");
    let program = builder.build().expect("intrinsic class must build");
    let debug = format!("{program:#?}");
    assert!(debug.contains("interfaces:"), "{debug}");
    assert!(
        debug.contains("bar"),
        "intrinsic signature missing: {debug}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn intrinsic_member_in_plain_class_is_loud_error() {
    let dir = scratch_dir(&[("Foo.as", "class Foo { intrinsic function bar():Void {} }\n")]);
    let mut builder = ProgramBuilder::new(FileSystemSourceProvider::with_root(dir.clone()));
    builder.add_class("Foo");
    let err = builder.build().expect_err("intrinsic member must fail");
    let messages: Vec<&str> = err
        .diagnostics()
        .iter()
        .map(|d| d.message.as_str())
        .collect();
    assert!(
        messages
            .iter()
            .any(|m| m.contains("only permitted in intrinsic classes")),
        "expected loud intrinsic-member diagnostic, got {messages:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
