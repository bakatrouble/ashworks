//! Semantic differential tests (FLEX-22): every case under
//! `tests/fixtures/ruffle-semantic/cases/<stem>/` (`Main.as` plus any
//! sibling sources and an `expected.txt` trace file) is compiled with
//! both the reference binary SDK `mxmlc` and this port's `mxmlc-cli`
//! entry point, both SWFs are executed headlessly in Ruffle, and the
//! observable `trace()` output (`avm_trace` log lines) must match
//! between the two compilers and against `expected.txt`. SWF bytes
//! are never compared.
//!
//! Gated like the optimizer Ruffle oracles: runs only with
//! `FLEXSDK_RUFFLE_ORACLE=1`, `$FLEX_HOME` pointing at the binary SDK,
//! and a Ruffle binary (`$FLEXSDK_RUFFLE_BIN`, else `$RUFFLE_BIN`,
//! else `/usr/bin/ruffle`). Without the gate the test returns
//! immediately, so the normal gate stays display-free. When the
//! selected binary is headless-capable (explicit
//! `RUFFLE_HEADLESS`/`FLEXSDK_RUFFLE_HEADLESS`, else a `--help`
//! probe — see `crate::ruffle_harness`) it runs display-less (no
//! Xvfb; see `docs/workflow/ruffle-headless.md`); otherwise, when
//! no `DISPLAY` is set the harness spawns its own Xvfb (never
//! `:99`-`:106`, killed by PID at test end) and a caller-provided
//! `DISPLAY` is used as-is. See
//! `docs/workflow/ruffle-semantic-tests.md`.

mod player;

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use player::{ensure_display, headless_enabled, ruffle_bin, run_ruffle};

use super::cli_basic::run_to_string;

fn scratch(stem: &str, which: &str) -> PathBuf {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!(
        "mxmlc-ruffle-sem-{stem}-{which}-{}-{n}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

/// Binary-SDK root from `$FLEX_HOME` (same convention as
/// `keep_generated`), or `None` (with a notice) when absent.
fn flex_home() -> Option<PathBuf> {
    let Some(flex) = std::env::var_os("FLEX_HOME").map(PathBuf::from) else {
        eprintln!("skip ruffle-semantic: FLEX_HOME unset");
        return None;
    };
    if !flex.join("bin").join("mxmlc").is_file() {
        eprintln!(
            "skip ruffle-semantic: no bin/mxmlc under FLEX_HOME={}",
            flex.display()
        );
        return None;
    }
    Some(flex)
}

/// Copy every fixture file of a case (except `expected.txt`) into
/// `dest`, preserving relative paths.
fn stage_case(case_dir: &Path, dest: &Path) -> Result<(), String> {
    fn copy_into(src_root: &Path, src: &Path, dest: &Path) -> Result<(), String> {
        for entry in std::fs::read_dir(src)
            .map_err(|e| format!("read {}: {e}", src.display()))?
            .flatten()
        {
            let path = entry.path();
            if path.is_dir() {
                copy_into(src_root, &path, dest)?;
            } else if path.file_name().is_some_and(|f| f != "expected.txt") {
                let rel = path
                    .strip_prefix(src_root)
                    .map_err(|e| format!("{}: {e}", path.display()))?;
                let target = dest.join(rel);
                if let Some(parent) = target.parent() {
                    std::fs::create_dir_all(parent)
                        .map_err(|e| format!("mkdir {}: {e}", parent.display()))?;
                }
                std::fs::copy(&path, &target)
                    .map_err(|e| format!("copy {} -> {}: {e}", path.display(), target.display()))?;
            }
        }
        Ok(())
    }
    std::fs::create_dir_all(dest).map_err(|e| format!("mkdir {}: {e}", dest.display()))?;
    copy_into(case_dir, case_dir, dest)
}

/// Flags both compilers receive verbatim for every case: debug keeps
/// `trace()` statements (`omitTrace = !debug && omit-trace` in the
/// reference adapter) identically on both sides.
fn common_flags(src_dir: &Path, out_swf: &Path) -> Vec<String> {
    vec![
        "-compiler.debug=true".to_string(),
        "-use-network=false".to_string(),
        "-target-player=10.2".to_string(),
        format!("-output={}", out_swf.display()),
        src_dir.join("Main.as").display().to_string(),
    ]
}

fn compile_ours(flex: &Path, src_dir: &Path, out_swf: &Path) -> Result<(), String> {
    // `cli::run` is the exact entry the `mxmlc-cli` binary forwards
    // to (`src/main.rs`), with this harness's flexlib added because
    // the reference launcher script supplies it implicitly.
    let mut args: Vec<String> = vec![
        "--flexlib".to_string(),
        flex.join("frameworks").display().to_string(),
    ];
    args.extend(common_flags(src_dir, out_swf));
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let (code, _out, err) = run_to_string(&refs);
    if code != 0 {
        return Err(format!("port mxmlc-cli exit {code}: {err}"));
    }
    if !out_swf.is_file() {
        return Err("port mxmlc-cli produced no SWF".to_string());
    }
    Ok(())
}

fn compile_ref(flex: &Path, src_dir: &Path, out_swf: &Path) -> Result<(), String> {
    let player_global = std::env::var_os("PLAYERGLOBAL_HOME")
        .unwrap_or_else(|| flex.join("frameworks").join("libs").join("player").into());
    let output = Command::new(flex.join("bin").join("mxmlc"))
        .args(common_flags(src_dir, out_swf))
        .current_dir(src_dir)
        .stdin(Stdio::null())
        .env("FLEX_HOME", flex)
        .env("PLAYERGLOBAL_HOME", player_global)
        .env(
            "SETUP_SH_VMARGS",
            golden_harness::reference::REFERENCE_JVM_ARGS,
        )
        .env("LC_ALL", golden_harness::reference::REFERENCE_LOCALE)
        .output()
        .map_err(|e| format!("spawn reference mxmlc: {e}"))?;
    if !output.status.success() || !out_swf.is_file() {
        return Err(format!(
            "reference mxmlc exit {:?}:\n{}",
            output.status.code(),
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    Ok(())
}

fn run_case(
    flex: &Path,
    ruffle: &Path,
    display: Option<&str>,
    cases_dir: &Path,
    stem: &str,
) -> Result<(), String> {
    let case_path = cases_dir.join(stem);
    let expected_text = std::fs::read_to_string(case_path.join("expected.txt"))
        .map_err(|e| format!("{stem}: read expected.txt: {e}"))?;
    let expected: Vec<String> = expected_text.lines().map(ToString::to_string).collect();
    let mut traces = Vec::new();
    for which in ["ref", "ours"] {
        let work = scratch(stem, which);
        let src_dir = work.join("src");
        stage_case(&case_path, &src_dir)?;
        let out_swf = work.join("out.swf");
        if which == "ref" {
            compile_ref(flex, &src_dir, &out_swf).map_err(|e| format!("{stem} [ref] {e}"))?;
        } else {
            compile_ours(flex, &src_dir, &out_swf).map_err(|e| format!("{stem} [ours] {e}"))?;
        }
        let got = run_ruffle(ruffle, &out_swf, &work, display)
            .map_err(|e| format!("{stem} [{which}] {e}"))?;
        traces.push(got);
    }
    let (ref_traces, ours_traces) = (&traces[0], &traces[1]);
    if ours_traces != ref_traces {
        return Err(format!(
            "{stem}: trace divergence\n  ref:  {ref_traces:?}\n  ours: {ours_traces:?}"
        ));
    }
    if *ours_traces != expected {
        return Err(format!(
            "{stem}: traces differ from expected.txt\n  expected: {expected:?}\n  ours:     {ours_traces:?}"
        ));
    }
    Ok(())
}

#[test]
fn ruffle_semantic_cases_match_reference() {
    if std::env::var("FLEXSDK_RUFFLE_ORACLE").as_deref() != Ok("1") {
        eprintln!("skipping ruffle-semantic (set FLEXSDK_RUFFLE_ORACLE=1)");
        return;
    }
    let Some(flex) = flex_home() else { return };
    let ruffle = ruffle_bin();
    if !ruffle.is_file() {
        eprintln!(
            "skip ruffle-semantic: no ruffle binary at {}",
            ruffle.display()
        );
        return;
    }
    let cases_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/mxmlc/fixtures/ruffle-semantic/cases");
    let mut stems: Vec<String> = std::fs::read_dir(&cases_dir)
        .expect("read ruffle-semantic cases dir")
        .flatten()
        .filter(|e| e.path().is_dir())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    stems.sort();
    assert!(
        !stems.is_empty(),
        "no semantic cases under {}",
        cases_dir.display()
    );
    // Headless mode needs no display at all (and spawns no Xvfb);
    // otherwise the guard below owns the display for the whole test.
    let headless = headless_enabled(&ruffle);
    let display_guard = if headless { None } else { ensure_display() };
    if !headless && display_guard.is_none() {
        return;
    }
    let display = display_guard.as_ref().map(|guard| guard.display.as_str());
    let mut failures: Vec<String> = Vec::new();
    for stem in &stems {
        match run_case(&flex, &ruffle, display, &cases_dir, stem) {
            Ok(()) => eprintln!("ruffle-semantic PASS {stem}"),
            Err(e) => {
                eprintln!("ruffle-semantic FAIL {e}");
                failures.push(e);
            }
        }
    }
    assert!(
        failures.is_empty(),
        "{} ruffle-semantic case(s) failed:\n{}",
        failures.len(),
        failures.join("\n")
    );
}
