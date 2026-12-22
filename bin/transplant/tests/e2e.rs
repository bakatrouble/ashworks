// SPDX-License-Identifier: LGPL-3.0-or-later
//! End-to-end validation with real compiler artifacts: compile a small
//! AS3 app with this workspace's `ashworks-compat mxmlc`, change one class, recompile,
//! transplant the fresh class SWF into the app, and assert with
//! `swf-inspect` + the raw-tag reader that every tag except the modified
//! `DoABC2` is byte-identical (payload and short/long header form), the
//! merged ABC re-parses, and verifier-lite passes.
//!
//! Guarded on `FLEX_HOME`: skips with a notice when unset. The
//! `ashworks-compat` binary is built by the nextest setup script
//! (see `.config/nextest.toml`) for nextest runs; set
//! `ASH_CLASSIC_BIN` to override binary discovery.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

use ash_swf::raw::RawSwf;
use ash_swf::raw::TAG_DO_ABC2;
use ash_transplant_lib::doabc::{parse_abc, split_doabc2};
use std::path::{Path, PathBuf};
use std::process::Command;
use swf::avm2::types::AbcFile;

const MAIN_V1: &str = "package {\n  import flash.display.Sprite;\n  public class Main extends Sprite {\n    public function Main() { this.name = Greeter.message(); }\n  }\n}\nclass Greeter {\n  public static function message():String { return \"hello v1\"; }\n}\n";

fn workspace_root() -> PathBuf {
    manifest_dir().join("../..")
}

fn locate_multicall() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("ASH_CLASSIC_BIN") {
        return Some(PathBuf::from(p));
    }
    let mut dirs = Vec::new();
    if let Ok(dir) = std::env::var("CARGO_TARGET_DIR") {
        dirs.push(PathBuf::from(dir));
    }
    dirs.push(workspace_root().join("target"));
    dirs.iter()
        .flat_map(|dir| [dir.join("release"), dir.join("debug")])
        .map(|profile| profile.join("ashworks-compat"))
        .find(|cand| cand.is_file())
}

fn transplant_bin() -> PathBuf {
    if let Ok(p) = std::env::var("CARGO_BIN_EXE_ash-transplant") {
        return PathBuf::from(p);
    }
    if let Ok(dir) = std::env::var("CARGO_TARGET_DIR") {
        return PathBuf::from(dir).join("debug/ash-transplant");
    }
    workspace_root().join("target/debug/ash-transplant")
}

fn compile(mxmlc: &Path, flex_home: &str, src_dir: &Path, main_as: &Path, out: &Path) {
    let output = Command::new(mxmlc)
        .arg("mxmlc")
        .env("FLEX_HOME", flex_home)
        .args(["-source-path"])
        .arg(src_dir)
        .args(["-output"])
        .arg(out)
        .arg(main_as)
        .output()
        .expect("run mxmlc (ashworks-compat)");
    assert!(
        output.status.success(),
        "mxmlc (ashworks-compat) failed for {}: stdout={} stderr={}",
        out.display(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

fn write_main(src_dir: &Path, message: &str) -> PathBuf {
    let main_as = src_dir.join("Main.as");
    std::fs::write(&main_as, MAIN_V1.replace("hello v1", message)).expect("write Main.as");
    main_as
}

/// Index of the `frame1` DoABC2 tag in `swf`; `None` payloads compare
/// through the raw-tag reader (code + header form + payload).
fn frame1_index(swf: &RawSwf) -> usize {
    for i in 0..swf.len() {
        let tag = swf.tag(i);
        if tag.code != TAG_DO_ABC2 {
            continue;
        }
        let (_, name, _) = split_doabc2(tag.payload).expect("split DoABC2");
        if name == b"frame1" {
            return i;
        }
    }
    panic!("no DoABC2 tag named frame1");
}

fn frame1_abc(swf: &RawSwf, idx: usize) -> AbcFile {
    let tag = swf.tag(idx);
    let (_, _, range) = split_doabc2(tag.payload).expect("split DoABC2");
    parse_abc(&tag.payload[range]).expect("parse ABC")
}

/// Every tag except the modified DoABC2 must be identical in code,
/// short/long header form, and payload. Returns the modified index.
fn assert_untouched_tags(app_bytes: &[u8], patched_bytes: &[u8]) -> usize {
    let app = RawSwf::parse(app_bytes).expect("parse app SWF");
    let patched = RawSwf::parse(patched_bytes).expect("parse patched SWF");
    assert_eq!(app.len(), patched.len(), "tag count changed");
    let modified = frame1_index(&app);
    assert_eq!(modified, frame1_index(&patched), "frame1 tag moved");
    for i in 0..app.len() {
        let (a, b) = (app.tag(i), patched.tag(i));
        assert_eq!(a.code, b.code, "tag {i} code changed");
        assert_eq!(a.form, b.form, "tag {i} header form changed");
        if i == modified {
            assert_ne!(a.payload, b.payload, "frame1 payload unchanged");
        } else {
            assert_eq!(a.payload, b.payload, "tag {i} payload changed");
        }
    }
    modified
}

fn assert_inspect_diff(app_bytes: &[u8], patched_bytes: &[u8], modified: usize) {
    let report = ash_inspect::diff_bytes(app_bytes, patched_bytes).expect("swf-inspect diff");
    assert!(
        report.header_divergence.is_none(),
        "header divergence: {:?}",
        report.header_divergence
    );
    assert_eq!(
        report.first_divergence.as_ref().map(|d| d.index),
        Some(Some(modified)),
        "first divergence is not the modified DoABC2: {:?}",
        report.first_divergence
    );
    assert_eq!(report.abc_units_a, report.abc_units_b, "ABC unit count");
    assert!(
        report
            .abc_diffs
            .iter()
            .all(|d| d.tag_index_a == Some(modified)),
        "ABC diffs outside the modified tag: {:?}",
        report.abc_diffs
    );
    assert!(
        report.abc_diffs.iter().any(|d| !d.equal),
        "modified ABC unit still compares equal"
    );
    // The merged ABC also re-walks cleanly through swf-inspect's summary.
    let parsed = ash_inspect::parse_bytes(patched_bytes).expect("swf-inspect parse patched");
    for (_, unit) in parsed.abc_units() {
        assert!(
            unit.summary.error.is_none(),
            "patched ABC summary error: {:?}",
            unit.summary.error
        );
    }
}

#[test]
fn transplant_compiled_app_roundtrip() {
    let Ok(flex_home) = std::env::var("FLEX_HOME") else {
        eprintln!("SKIP e2e transplant test: FLEX_HOME unset");
        return;
    };
    let Some(mxmlc) = locate_multicall() else {
        eprintln!(
            "SKIP e2e transplant test: no ashworks-compat binary found \
             (build with `cargo build --release -p ashworks-compat --bin ashworks-compat` or set ASH_CLASSIC_BIN)"
        );
        return;
    };

    let dir = std::env::temp_dir().join(format!("abc-transplant-e2e-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let src_dir = dir.join("src");
    std::fs::create_dir_all(&src_dir).expect("create src dir");
    let app_path = dir.join("app.swf");
    let fresh_path = dir.join("fresh.swf");
    let patched_path = dir.join("patched.swf");

    // Greeter is an internal class in the entry file so our compiler's
    // output always defines it (see dev-loop doc).
    let main_as = write_main(&src_dir, "hello v1");
    compile(&mxmlc, &flex_home, &src_dir, &main_as, &app_path);
    let main_as = write_main(&src_dir, "hello v2 gloriously longer");
    compile(&mxmlc, &flex_home, &src_dir, &main_as, &fresh_path);

    let output = Command::new(transplant_bin())
        .args(["--app"])
        .arg(&app_path)
        .args(["--main", "frame1", "--replace"])
        .arg(format!("{}:Greeter", fresh_path.display()))
        .args(["-o"])
        .arg(&patched_path)
        .output()
        .expect("run abc-transplant");
    assert!(
        output.status.success(),
        "transplant failed: stdout={} stderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );

    let app_bytes = std::fs::read(&app_path).expect("read app SWF");
    let patched_bytes = std::fs::read(&patched_path).expect("read patched SWF");

    let modified = assert_untouched_tags(&app_bytes, &patched_bytes);
    assert_inspect_diff(&app_bytes, &patched_bytes, modified);

    // Merged ABC re-parses and verifier-lite passes against the input.
    let app_swf = RawSwf::parse(&app_bytes).expect("re-parse app");
    let patched_swf = RawSwf::parse(&patched_bytes).expect("re-parse patched");
    let app_abc = frame1_abc(&app_swf, modified);
    let merged_abc = frame1_abc(&patched_swf, modified);
    ash_transplant_lib::verify::verify_abc(&merged_abc, &app_abc)
        .expect("verifier-lite on merged ABC");
    let dump = ash_inspect::render_symbolic_abc(&merged_abc);
    assert!(
        dump.contains("hello v2 gloriously longer"),
        "merged ABC does not contain the fresh class body"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

/// Package dir at run time (`CARGO_MANIFEST_DIR` is set by cargo
/// test/nextest for the test binary; never bake it at compile time,
/// so reflink-copied target dirs reuse binaries without stale
/// checkout paths). Fallback for direct binary execution: nearest
/// cwd ancestor holding a `Cargo.toml`.
fn manifest_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("CARGO_MANIFEST_DIR") {
        return PathBuf::from(dir);
    }
    let mut dir = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    loop {
        if dir.join("Cargo.toml").is_file() {
            return dir;
        }
        assert!(
            dir.pop(),
            "CARGO_MANIFEST_DIR unset and no Cargo.toml above cwd; run via cargo test/nextest"
        );
    }
}
