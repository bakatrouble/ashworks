//! Probe-compare against the Java reference tool when the SDK is
//! present: exit code, stdout/stderr (byte counts and root paths
//! masked), output-file sets, and semantic ABC/SWF summaries
//! (via the `abc` decoder) match. Cases whose Java output has no
//! port equivalent (`-f` flow graph on stdout, doc `<description>`
//! text) are intentionally not compared here; see
//! `docs/workflow/small-tools.md`.

use std::path::Path;

use crate::common::{
    TempDir, abc_summary, normalize_output, reference_sdk, run_port, run_reference, swf_summary,
    tree_files,
};

fn java_available(sdk: &Path) -> bool {
    sdk.join("bin/asc").exists()
        && std::process::Command::new("java")
            .arg("-version")
            .output()
            .is_ok_and(|o| o.status.success())
}

#[allow(
    clippy::case_sensitive_file_extension_comparisons,
    reason = "test helper matches our own lowercase outputs"
)]
fn semantic_tree(root: &Path) -> Vec<String> {
    tree_files(root)
        .into_iter()
        .map(|rel| {
            let path = root.join(&rel);
            if rel.ends_with(".abc") {
                let bytes = std::fs::read(&path).unwrap_or_default();
                format!("{rel} {}", abc_summary(&bytes))
            } else if rel.ends_with(".swf") {
                let bytes = std::fs::read(&path).unwrap_or_default();
                format!("{rel} {}", swf_summary(&bytes))
            } else if rel.ends_with(".exe") {
                let bytes = std::fs::read(&path).unwrap_or_default();
                let magic_ok = bytes.len() >= 8
                    && bytes[bytes.len() - 8..bytes.len() - 4] == [0x56, 0x34, 0x12, 0xFA];
                format!("{rel} exe magic_ok={magic_ok} has_abc={}", bytes.len() > 16)
            } else if rel.ends_with(".log") || rel.contains("_warnings.txt") {
                let text = std::fs::read_to_string(&path).unwrap_or_default();
                format!("{rel} {}", crate::common::normalize_output(&text, root))
            } else {
                format!("{rel} exists")
            }
        })
        .collect()
}

fn compare_case(sdk: &Path, tag: &str, setup: impl Fn(&TempDir), args: &[&str]) {
    if !java_available(sdk) {
        eprintln!("SKIP probe-compare: java/asc unavailable");
        return;
    }
    let ref_dir = TempDir::new(&format!("ref-{tag}"));
    setup(&ref_dir);
    let port_dir = TempDir::new(&format!("port-{tag}"));
    setup(&port_dir);
    let reference = run_reference(sdk, &ref_dir.path, args);
    let port = run_port(&port_dir.path, args);
    assert_eq!(port.code, reference.code, "[{tag}] exit");
    assert_eq!(
        normalize_output(&port.stdout, &port_dir.path),
        normalize_output(&reference.stdout, &ref_dir.path),
        "[{tag}] stdout"
    );
    assert_eq!(
        normalize_output(&port.stderr, &port_dir.path),
        normalize_output(&reference.stderr, &ref_dir.path),
        "[{tag}] stderr"
    );
    assert_eq!(
        semantic_tree(&port_dir.path),
        semantic_tree(&ref_dir.path),
        "[{tag}] output tree"
    );
}

#[test]
fn probe_compare_core_cases() {
    let Some(sdk) = reference_sdk() else {
        eprintln!("SKIP probe-compare: no reference SDK");
        return;
    };
    compare_case(
        &sdk,
        "good",
        |d| d.write_src("Good.as", "var x = 1;\n"),
        &["src/Good.as"],
    );
    compare_case(
        &sdk,
        "bad",
        |d| d.write_src("Bad.as", "var x = 1 + ;\n"),
        &["src/Bad.as"],
    );
    compare_case(
        &sdk,
        "int",
        |d| d.write_src("T.as", "var x:int = 1;\n"),
        &["src/T.as"],
    );
    compare_case(
        &sdk,
        "class",
        |d| d.write_src("C.as", "package { public class C {} }\n"),
        &["src/C.as"],
    );
    compare_case(
        &sdk,
        "strict",
        |d| d.write_src("Foo.as", "foo();\n"),
        &["-strict", "src/Foo.as"],
    );
    compare_case(
        &sdk,
        "swf",
        |d| d.write_src("Good.as", "var x = 1;\n"),
        &["-swf", "com.example.Main,550,400", "src/Good.as"],
    );
    compare_case(
        &sdk,
        "coach",
        |d| d.write_src("Good.as", "var x = 1;\n"),
        &["-coach", "src/Good.as"],
    );
    compare_case(
        &sdk,
        "log",
        |d| d.write_src("Good.as", "var x = 1;\n"),
        &["-log", "src/Good.as"],
    );
    compare_case(
        &sdk,
        "circular",
        |d| {
            d.write_src(
                "C.as",
                "class A extends B {}\nclass B extends A {}\nclass C extends A {}\n",
            );
        },
        &["src/C.as"],
    );
    compare_case(&sdk, "help", |_| {}, &["-h"]);
    compare_case(&sdk, "missing", |_| {}, &["src/Missing.as"]);
}
