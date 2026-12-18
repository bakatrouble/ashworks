//! Slice-1 `-jobs` switch (FLEX-1, see `docs/workflow/parallelize.md`):
//! flag validation in reference style, and — opt-in via
//! `JOBS_EQUIVALENCE=1` with `$FLEX_HOME` pointing at the binary SDK —
//! a corpus equivalence sweep: the first 60 golden-corpus cases
//! compiled with `-jobs=1` vs `-jobs=4` in the *same* staged workdir
//! must produce identical exit codes, stdout, stderr, and masked
//! SWF digests (the harness masked comparator). Opt-in like
//! `VERIFY_ABC` because a full SDK-backed sweep is minutes-long;
//! the always-on stage-level proof lives in `flex-swc`'s
//! `parallel_load` tests.

use std::path::{Path, PathBuf};
use std::time::Instant;

use super::cli_basic::run_to_string;

#[test]
fn jobs_invalid_values_rejected_in_reference_style() {
    for (flag, shown) in [
        ("-jobs=0", "0"),
        ("-jobs=-2", "-2"),
        ("--jobs=abc", "abc"),
        ("-j=0", "0"),
        ("-jobs=2048", "2048"),
        ("-jobs=1.5", "1.5"),
    ] {
        let (code, out, err) = run_to_string(&[flag, "Missing.as"]);
        assert_eq!(code, 1, "{flag}: stderr was: {err}");
        assert!(
            err.contains(&format!(
                "command line: Error: variable jobs specifies illegal value '{shown}'"
            )),
            "{flag}: stderr was: {err}"
        );
        assert!(
            out.contains("Apache Flex Compiler (mxmlc)"),
            "{flag}: stdout was: {out}"
        );
    }
}

#[test]
fn jobs_accepted_spellings_reach_the_compile() {
    // Baseline: a missing target fails at read time, jobs or not.
    let (base_code, base_out, base_err) = run_to_string(&["Missing.as"]);
    assert_eq!(base_code, 1);
    assert!(base_err.contains("cannot read"), "stderr was: {base_err}");
    for flag in ["-jobs=1", "--jobs=2", "-j=3", "-jobs", "-j", "--jobs"] {
        let (code, _, err) = run_to_string(&[flag, "Missing.as"]);
        assert_eq!(code, base_code, "{flag}: stderr was: {err}");
        assert!(
            err.contains("cannot read"),
            "{flag} must reach the target read: {err}"
        );
        assert!(!err.contains("jobs specifies illegal"), "{flag}: {err}");
    }
    // Explicit serial is byte-identical to the absent-flag baseline.
    let (code, out, err) = run_to_string(&["-jobs=1", "Missing.as"]);
    assert_eq!(
        (code, out.as_str(), err.as_str()),
        (base_code, base_out.as_str(), base_err.as_str())
    );
}

fn flex_home() -> Option<PathBuf> {
    let Some(flex) = std::env::var_os("FLEX_HOME").map(PathBuf::from) else {
        eprintln!("skip: FLEX_HOME unset");
        return None;
    };
    if !flex
        .join("frameworks/libs/player/11.1/playerglobal.swc")
        .is_file()
    {
        eprintln!("skip: playerglobal 11.1 absent under FLEX_HOME");
        return None;
    }
    Some(flex)
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mxmlc-jobs-equiv-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

/// Mask the `(NNN bytes)` counts in the success line: the raw SWF
/// byte length varies between *serial* runs too (volatile masked
/// windows — ProductInfo/`dc:date` — change compressed size), so
/// the count is a function of the masked-out bytes, not of `jobs`.
/// Verified 2026-12-16 on `basic-loader`: repeated `-jobs=1` runs
/// flip 962/963 bytes with identical masked digests.
fn mask_byte_counts(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find(" (") {
        let Some(close_rel) = rest[open..].find(" bytes)") else {
            break;
        };
        let digits = &rest[open + 2..open + close_rel];
        if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
            break;
        }
        out.push_str(&rest[..open + 2]);
        out.push_str("<N>");
        rest = &rest[open + close_rel + " bytes)".len()..];
    }
    out.push_str(rest);
    out
}

/// One compile's observable projection: exit code, stdout, stderr,
/// and the output SWF's masked digest when present (the repo's
/// comparator — raw bytes are volatile even serially, see above).
fn compile_projection(
    flexlib: &str,
    jobs_flag: &str,
    target: &Path,
    output: &Path,
) -> (String, String, String, String) {
    let _ = std::fs::remove_file(output);
    let args = [
        format!("--flexlib={flexlib}"),
        jobs_flag.to_string(),
        format!("-output={}", output.display()),
        target.to_string_lossy().into_owned(),
    ];
    let mut out = String::new();
    let mut err = String::new();
    let code = flex_sdk_cli::mxmlc::cli::run(&args, &mut out, &mut err);
    let swf = match std::fs::read(output) {
        Ok(bytes) => golden_harness::swf::masked_swf_digest(&bytes)
            .unwrap_or_else(|| "<no-digest>".to_string()),
        Err(_) => "<no-swf>".to_string(),
    };
    (format!("{code:?}"), mask_byte_counts(&out), err, swf)
}

#[test]
fn corpus_jobs1_vs_jobs4_identical() {
    if std::env::var("JOBS_EQUIVALENCE").as_deref() != Ok("1") {
        eprintln!("skip corpus jobs equivalence (set JOBS_EQUIVALENCE=1)");
        return;
    }
    let Some(flex) = flex_home() else { return };
    let flexlib = flex.join("frameworks").to_string_lossy().into_owned();
    let sdk_src = golden_harness::corpus::sdk_src_dir();
    let cases = golden_harness::corpus::corpus();
    // Default: first 60 cases. `JOBS_EQUIVALENCE_RANGE=<a>:<b>`
    // selects a slice of the corpus (half-open) so the sweep can
    // be sharded across runs; the >=50 claim is for the default.
    let range = std::env::var("JOBS_EQUIVALENCE_RANGE")
        .ok()
        .and_then(|raw| {
            let (a, b) = raw.split_once(':')?;
            Some((
                a.trim().parse::<usize>().ok()?,
                b.trim().parse::<usize>().ok()?,
            ))
        });
    let (start, end) = range.unwrap_or((0, 60));
    let subset: Vec<_> = cases.into_iter().skip(start).take(end - start).collect();
    if range.is_none() {
        assert!(subset.len() >= 50, "corpus subset shrank below 50 cases");
    }
    assert!(!subset.is_empty(), "empty corpus range {start}:{end}");

    let (mut serial_total, mut parallel_total) = (0u128, 0u128);
    for (idx, case) in subset.iter().enumerate() {
        let dir = scratch(case.name);
        for (from, dest) in case
            .staged_files(&sdk_src)
            .unwrap_or_else(|e| panic!("stage {}: {e}", case.name))
        {
            let to = dir.join(&dest);
            if let Some(parent) = to.parent() {
                std::fs::create_dir_all(parent).expect("stage parent dir");
            }
            std::fs::copy(&from, &to).expect("stage source");
        }
        let target = dir.join(case.staged_rel_src());
        let output = dir.join("output.swf");

        let t0 = Instant::now();
        let serial = compile_projection(&flexlib, "-jobs=1", &target, &output);
        serial_total += t0.elapsed().as_millis();

        let t0 = Instant::now();
        let parallel = compile_projection(&flexlib, "-jobs=4", &target, &output);
        parallel_total += t0.elapsed().as_millis();

        assert_eq!(
            serial, parallel,
            "case {}: jobs=1 vs jobs=4 outputs differ",
            case.name
        );
        eprintln!("jobs-equiv case {} ({}): identical", start + idx, case.name);
        let _ = std::fs::remove_dir_all(&dir);
    }
    eprintln!(
        "corpus jobs equivalence: {} cases identical; wall clock jobs=1 {serial_total}ms vs jobs=4 {parallel_total}ms (in-process, same run)",
        subset.len()
    );
}
