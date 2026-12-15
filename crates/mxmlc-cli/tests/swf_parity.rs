//! SWF output parity: every compiling blessed case's `-output` SWF
//! compared tag-by-tag against `tests/blessed/cases/<case>/output.swf`
//! with [`flex_linker::compare_swf`] (header + tag names exact,
//! [`flex_linker::SWF_PARITY_ALLOW_LIST`] masked).
//!
//! Buckets mirror the allow-list module: `byte-identical` (raw equal),
//! `tag-stream-identical` (names equal), `allow-listed` (names equal and
//! every payload difference is A1/A2/A3), `divergent` (anything else —
//! the 7 documented inventory gaps). The divergent SET is pinned by name:
//! any case entering or leaving it fails the test — and the pinned counts
//! below fail on ANY change, better or worse, so the allow-list, the pins
//! and the spike doc stay in sync deliberately.
//!
//! Needs the reference SDK (`FLEX_HOME`) and the SDK source checkout
//! (in-tree `apache-flex-sdk-4.16.1-src`, overridable with `FLEX_SDK_SRC`);
//! skips otherwise. Single-file staging mirrors `tests/collect_blessed.sh`.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

use std::path::{Path, PathBuf};
use std::process::Command;

// Parity pins, measured 2026-12-15 (see docs/workflow/spike-linker.md
// §12 and docs/workflow/canon-drift.md §3): byte-identical 0/34,
// tag-stream 32/34, allow-listed 32/34, divergent exactly
// {fxg-compile-tests, spark-hello-world}. The Dec-11 pins (27/27 over
// 28 compiling cases) predate the Dec-14/15 corpus growth (34
// compiling cases) and phase-out batch 3's insertion-order emission:
// 30 cases differ from the blessed SWFs only in SymbolClass entry
// order (allow entry A4 — the reference order is a HashMap walk) plus
// the A1–A3 fields. fxg-compile-tests is NO-OUTPUT under this
// harness's single-file staging (it needs the corpus `pkg:` sibling
// staging for <local:bg01>), and spark-hello-world keeps the
// documented generated-`_Styles` `__brokenImage` gap.
// Update deliberately only, with the doc updated to match — any new
// difference (a fix landing, a regression, a new volatile field) trips
// these on purpose.
const BYTE_PIN: usize = 0;
const TAG_PIN: usize = 32;
const ALLOW_PIN: usize = 32;
const DIVERGENT_PIN: &[&str] = &["fxg-compile-tests", "spark-hello-world"];

fn exe() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_mxmlc-cli"))
}

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

fn sdk_src_dir() -> PathBuf {
    match std::env::var("FLEX_SDK_SRC") {
        Ok(p) => PathBuf::from(p),
        Err(_) => workspace_root().join("apache-flex-sdk-4.16.1-src"),
    }
}

fn spec_src(case_dir: &Path) -> Option<String> {
    let spec = std::fs::read_to_string(case_dir.join("spec.json")).ok()?;
    let key = "\"src\"";
    let start = spec.find(key)?;
    let colon = spec[start..].find(':')?;
    let quote = spec[start + colon..].find('"')?;
    let rest = &spec[start + colon + quote + 1..];
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mxmlc-swf-parity-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

/// One case's tally: which buckets it counts toward, and its row.
#[allow(
    clippy::struct_excessive_bools,
    reason = "four independent parity buckets, one flag per bucket"
)]
struct CaseTally {
    byte_identical: bool,
    tag_stream: bool,
    allow_listed: bool,
    divergent: bool,
    row: String,
}

/// Compile one blessed case and compare its output SWF tag-by-tag.
fn check_case(case: &str, cases_root: &Path, sdk_src: &Path, flex_home: &str) -> CaseTally {
    let case_dir = cases_root.join(case);
    let missing = |row: String| CaseTally {
        byte_identical: false,
        tag_stream: false,
        allow_listed: false,
        divergent: true,
        row,
    };
    let Some(src_rel) = spec_src(&case_dir) else {
        return missing(format!("{case}: NO-SPEC-SRC"));
    };
    let src = sdk_src.join(&src_rel);
    if !src.is_file() {
        return missing(format!("{case}: MISSING-SRC {src_rel}"));
    }
    let dir = scratch(case);
    // Matrix-style staging (mirrors /tmp/opencode/run_matrix.sh AND
    // tests/collect_blessed.sh): the target's basename is copied into
    // the scratch dir and passed as a bare name. Absolute-path staging
    // would derive `tmp.…` staged packages (different frame labels,
    // and the known SkinnableContainer driver failure on 3 MXML rows)
    // — the blessed SWFs were built from bare-name targets.
    let base = src.file_name().unwrap().to_string_lossy().into_owned();
    std::fs::copy(&src, dir.join(&base)).expect("stage target");
    let out = Command::new(exe())
        .current_dir(&dir)
        .env("FLEX_HOME", flex_home)
        .args([
            format!("-output={}", dir.join("output.swf").display()),
            base.clone(),
        ])
        .output()
        .expect("run mxmlc-cli");
    if !out.status.success() {
        let row = format!(
            "{case}: NO-OUTPUT exit={:?} stderr={}",
            out.status.code(),
            String::from_utf8_lossy(&out.stderr)
                .trim()
                .replace('\n', " | ")
        );
        let _ = std::fs::remove_dir_all(&dir);
        return missing(row);
    }
    let ours = std::fs::read(dir.join("output.swf")).unwrap_or_default();
    let blessed = std::fs::read(case_dir.join("output.swf")).unwrap_or_default();
    let _ = std::fs::remove_dir_all(&dir);
    match flex_linker::compare_swf(&ours, &blessed) {
        flex_linker::SwfParity::ByteIdentical => CaseTally {
            byte_identical: true,
            tag_stream: true,
            allow_listed: true,
            divergent: false,
            row: format!("{case}: byte-identical"),
        },
        flex_linker::SwfParity::AllowListed { applied } => CaseTally {
            byte_identical: false,
            tag_stream: true,
            allow_listed: true,
            divergent: false,
            row: format!("{case}: allow-listed [{}]", applied.join(",")),
        },
        flex_linker::SwfParity::Divergent { kind, detail } => {
            // Tag-name/header divergences are not tag-stream-identical;
            // payload-only divergences outside the allow-list still are.
            CaseTally {
                byte_identical: false,
                tag_stream: kind != "tag-names" && kind != "header" && kind != "probe",
                divergent: true,
                allow_listed: false,
                row: format!("{case}: DIVERGENT {kind} {detail}"),
            }
        }
    }
}

#[test]
fn swf_parity_matrix() {
    let flex_home = std::env::var("FLEX_HOME").unwrap_or_default();
    if flex_home.is_empty() || !Path::new(&flex_home).join("bin").join("mxmlc").exists() {
        eprintln!("SKIP swf_parity_matrix: FLEX_HOME SDK not present");
        return;
    }
    let sdk_src = sdk_src_dir();
    if !sdk_src.is_dir() {
        eprintln!("SKIP swf_parity_matrix: SDK sources not present");
        return;
    }
    let cases_root = workspace_root().join("tests").join("blessed").join("cases");
    let mut cases: Vec<String> = std::fs::read_dir(&cases_root)
        .expect("blessed cases dir")
        .filter_map(|entry| {
            let entry = entry.ok()?;
            let name = entry.file_name().to_string_lossy().into_owned();
            if entry.path().join("output.swf").is_file() {
                Some(name)
            } else {
                None
            }
        })
        .collect();
    cases.sort();
    assert!(!cases.is_empty(), "no compiling blessed cases found");

    let mut byte_identical = 0usize;
    let mut tag_stream = 0usize;
    let mut allow_listed = 0usize;
    let mut divergent_cases: Vec<String> = Vec::new();
    let mut rows: Vec<String> = Vec::new();
    for case in &cases {
        let tally = check_case(case, &cases_root, &sdk_src, &flex_home);
        byte_identical += usize::from(tally.byte_identical);
        tag_stream += usize::from(tally.tag_stream);
        allow_listed += usize::from(tally.allow_listed);
        if tally.divergent {
            divergent_cases.push(case.clone());
        }
        rows.push(tally.row);
    }
    let divergent = divergent_cases.len();

    println!(
        "swf parity: byte-identical {byte_identical}/{} tag-stream {tag_stream}/{} allow-listed {allow_listed}/{} divergent {divergent}",
        cases.len(),
        cases.len(),
        cases.len()
    );
    println!(
        "allow-list: {}",
        flex_linker::SWF_PARITY_ALLOW_LIST
            .iter()
            .map(|e| format!("{}({}:{})", e.id, e.location, e.field))
            .collect::<Vec<_>>()
            .join(" ")
    );
    for row in &rows {
        println!("  {row}");
    }
    // The divergent SET is pinned, not just its size: any case entering
    // or leaving it (a fix landing, a regression, a new volatile field)
    // fails here first, forcing a deliberate pin+doc update.
    let mut divergent_sorted = divergent_cases.clone();
    divergent_sorted.sort();
    let mut pin_sorted: Vec<String> = DIVERGENT_PIN
        .iter()
        .map(std::string::ToString::to_string)
        .collect();
    pin_sorted.sort();
    assert_eq!(
        divergent_sorted, pin_sorted,
        "divergent set moved: update DIVERGENT_PIN + docs/workflow/spike-linker.md"
    );
    // Pins fail on ANY count change — update deliberately with the doc.
    assert_eq!(
        byte_identical, BYTE_PIN,
        "byte-identical pin moved: update BYTE_PIN + docs/workflow/spike-linker.md"
    );
    assert_eq!(
        tag_stream, TAG_PIN,
        "tag-stream pin moved: update TAG_PIN + docs/workflow/spike-linker.md"
    );
    assert_eq!(
        allow_listed, ALLOW_PIN,
        "allow-listed pin moved: update ALLOW_PIN + docs/workflow/spike-linker.md"
    );
}
