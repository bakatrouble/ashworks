//! SWF output parity: every compiling blessed case's `-output` SWF
//! compared tag-by-tag against `tests/blessed/cases/<case>/output.swf`
//! with [`golden_harness::swf_parity::compare_swf`] (header + tag names exact,
//! [`golden_harness::swf_parity::SWF_PARITY_ALLOW_LIST`] masked).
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
//! skips otherwise. Staging mirrors `tests/collect_blessed.sh` via the
//! corpus staging plan (`golden_harness::corpus_stage`: main source at
//! its `root:`-relative path plus `pkg:`/`sib:` siblings; relative
//! compile arg from the staged workdir, like the blessing runs).
//!
//! Cases run in parallel (dynamic work queue over `std::thread::scope`,
//! mirroring the golden-harness fabricated runner): indexed results are
//! printed in case order after all workers join, so observable output
//! matches the serial loop. Workers = `FLEXSDK_PARITY_JOBS` (parsed
//! `>= 1`, invalid/0 ignored), else `min(available_parallelism, case
//! count)`. Each case keeps its own scratch dir (case name + pid keys
//! stay distinct within a process) and its own subprocess.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

use std::path::{Path, PathBuf};
use std::process::Command;

// Parity pins, measured 2026-12-18 on the 277-case compiling corpus
// after the FLEX-277 product fixes and the user-approved comparator
// masks (see docs/workflow/spike-linker.md §12 and
// docs/workflow/swf-parity-divergence.md): byte-identical 0/277,
// tag-stream 277/277, allow-listed 267/277, divergent exactly the
// 10 cases in DIVERGENT_PIN below (9 SWF-embed DefineShape payload
// diffs + fxg-compile-tests ExportAssets random names).
// Before/after on this corpus: divergent 95 (master) → 50 (product
// fixes: FrameLabel 56→0, NO-OUTPUT 2→0) → 14 (masks A5/A6) → 10
// (grid-identity dedup).
// Most cases differ from the blessed SWFs
// only in SymbolClass entry order (allow entry A4 — the reference
// order is a HashMap walk) plus the A1–A3 fields.
// spark-designlayer compiles allow-listed [A2,A3,A4]: layered
// children collect type views through the DesignLayer splice
// (`SyntaxAnalyzer.java:490-518`) and the root default-property
// check stays silent without a view (`DocumentBuilder.java:646-656`,
// `AbstractBuilder.java:1210-1215`). halo-mxitemrenderer is
// allow-listed since the FLEX-32 lane (inherited-id suppression,
// `MxmlDocument.java:343-359`; swf-divergent.md §5) — this lane's
// pre-FLEX-32 base matrix reads tag-stream 92/94, allow-listed
// 89/94 with halo NO-OUTPUT, so these pins are the merged-tree
// values (designlayer row measured here, halo row from FLEX-32).
// fxg-compile-tests diverges first at `ExportAssets` (per-run
// random `Graphic-<int>` names, `FXG2SWFTranscoder.java:811-819`);
// spark-hello-world is allow-listed since the hellorder lane:
// staged assets define/export in owning-unit `DependencyWalker`
// visit order with Java `HashSet` bucket edges
// (`CULinkable.java:42-47,122-124`, `FlexMovie.java:219-229`,
// `SimpleMovie.java:258-284`), so its tag stream matches blessed
// exactly. spark-fxg2runtime and
// spark-layoutdirection differ only in the `_embed_mxml_` trailing
// path-hash digits (`AtEmbed.java:362-370`): the blessed SWFs were
// built in a different workdir; allow entry A6 masks those digit
// segments since FLEX-277 (mirroring the golden-harness
// `parity_mask.rs` EMBED-MANGLED-HASH), so both are allow-listed.
// Update deliberately only, with the doc updated to match — any new
// difference (a fix landing, a regression, a new volatile field) trips
// these on purpose.
const BYTE_PIN: usize = 0;
const TAG_PIN: usize = 277;
const ALLOW_PIN: usize = 267;
const DIVERGENT_PIN: &[&str] = &[
    "arcade-dropdownlistbuttonskin",
    "arcade-hsliderthumbskin",
    "arcade-scrollbarleftbuttonskin",
    "arcade-scrollbarrightbuttonskin",
    "arcade-scrollbarupbuttonskin",
    "arcade-spinnerincrbuttonskin",
    "arcade-videoplayervolumebarthumbskin-fullscreen",
    "arcade-videoplayervolumebarthumbskin-normal",
    "arcade-vscrollbarthumbskin",
    "fxg-compile-tests",
];

fn exe() -> PathBuf {
    golden_harness::corpus::bin_exe("CARGO_BIN_EXE_mxmlc-cli")
}

fn workspace_root() -> PathBuf {
    golden_harness::corpus::workspace_root()
}

fn sdk_src_dir() -> PathBuf {
    golden_harness::corpus::sdk_src_dir()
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

/// Stage one case into `dir` per its corpus plan (or single-file when
/// the blessed dir has no matching corpus row); returns the staged
/// main-source rel path.
fn stage_case_files(
    dir: &Path,
    case: Option<&golden_harness::corpus::Case>,
    src: &Path,
    sdk_src: &Path,
) -> Result<String, String> {
    if let Some(case) = case {
        for (from, dest) in &case.staged_files(sdk_src)? {
            let to = dir.join(dest);
            if let Some(parent) = to.parent() {
                std::fs::create_dir_all(parent).expect("stage parent dir");
            }
            std::fs::copy(from, &to).expect("stage target");
        }
        Ok(case.staged_rel_src())
    } else {
        let base = src.file_name().unwrap().to_string_lossy().into_owned();
        std::fs::copy(src, dir.join(&base)).expect("stage target");
        Ok(base)
    }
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
    // Corpus staging plan (root:/sib:/pkg: flags), the same layout
    // tests/collect_blessed.sh blessed with: the staged rel path is
    // passed relative to the scratch workdir (absolute-path staging
    // would derive `tmp.…` staged packages — different frame labels —
    // while the blessed SWFs were built from relative staged targets).
    let corpus_case = golden_harness::corpus::corpus()
        .into_iter()
        .find(|c| c.name == case);
    let staged_rel = match stage_case_files(&dir, corpus_case.as_ref(), &src, sdk_src) {
        Ok(rel) => rel,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&dir);
            return missing(format!("{case}: STAGING-ERROR {e}"));
        }
    };
    let mut pargs = vec![format!("-output={}", dir.join("output.swf").display())];
    if let Some(case) = &corpus_case {
        for entry in case.source_path_entries() {
            pargs.push(format!("-source-path+={}", dir.join(entry).display()));
        }
    }
    pargs.push(staged_rel);
    let out = Command::new(exe())
        .current_dir(&dir)
        .env("FLEX_HOME", flex_home)
        .args(pargs)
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
    match golden_harness::swf_parity::compare_swf(&ours, &blessed) {
        golden_harness::swf_parity::SwfParity::ByteIdentical => CaseTally {
            byte_identical: true,
            tag_stream: true,
            allow_listed: true,
            divergent: false,
            row: format!("{case}: byte-identical"),
        },
        golden_harness::swf_parity::SwfParity::AllowListed { applied } => CaseTally {
            byte_identical: false,
            tag_stream: true,
            allow_listed: true,
            divergent: false,
            row: format!("{case}: allow-listed [{}]", applied.join(",")),
        },
        golden_harness::swf_parity::SwfParity::Divergent { kind, detail } => {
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

/// Worker count: `FLEXSDK_PARITY_JOBS` override (invalid/0 ignored),
/// else machine parallelism, capped at the case count, at least 1.
fn parity_jobs(case_count: usize) -> usize {
    let machine = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
    let wanted = std::env::var("FLEXSDK_PARITY_JOBS")
        .ok()
        .and_then(|v| v.trim().parse::<usize>().ok())
        .filter(|&n| n >= 1)
        .unwrap_or(machine);
    wanted.min(case_count).max(1)
}

/// Run `check_case` over all cases on a dynamic work queue (see module
/// doc); tallies come back in case order, exactly as the serial loop
/// produced them.
fn run_cases(
    cases: &[String],
    cases_root: &Path,
    sdk_src: &Path,
    flex_home: &str,
) -> Vec<CaseTally> {
    let jobs = parity_jobs(cases.len());
    let next = std::sync::atomic::AtomicUsize::new(0);
    let mut indexed: Vec<(usize, CaseTally)> = Vec::new();
    std::thread::scope(|scope| {
        let mut handles = Vec::with_capacity(jobs);
        for _ in 0..jobs {
            let next = &next;
            handles.push(scope.spawn(move || {
                let mut local = Vec::new();
                loop {
                    let idx = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some(case) = cases.get(idx) else { break };
                    local.push((idx, check_case(case, cases_root, sdk_src, flex_home)));
                }
                local
            }));
        }
        for handle in handles {
            indexed.extend(handle.join().expect("parity worker panicked"));
        }
    });
    indexed.sort_by_key(|entry| entry.0);
    indexed.into_iter().map(|(_, tally)| tally).collect()
}

#[test]
fn swf_parity_matrix() {
    // Locate-only via the shared rule (FLEX-268): the located home
    // is passed into the port subprocess env explicitly by
    // check_case; the test process env is never mutated.
    let Some(flex_home) =
        golden_harness::reference_sdk::reference_sdk_path_or_skip("swf_parity_matrix", "bin/mxmlc")
    else {
        return;
    };
    let flex_home = flex_home
        .parent()
        .and_then(Path::parent)
        .expect("bin/mxmlc parent chain")
        .to_string_lossy()
        .into_owned();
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

    let tallies = run_cases(&cases, &cases_root, &sdk_src, &flex_home);
    let mut byte_identical = 0usize;
    let mut tag_stream = 0usize;
    let mut allow_listed = 0usize;
    let mut divergent_cases: Vec<String> = Vec::new();
    let mut rows: Vec<String> = Vec::with_capacity(tallies.len());
    for (case, tally) in cases.iter().zip(tallies) {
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
        golden_harness::swf_parity::SWF_PARITY_ALLOW_LIST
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
