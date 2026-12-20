//! One-compile staging for the blessed-case parity matrices
//! (FLEX-311): stage a case per its corpus plan and run `mxmlc`
//! once with both `-output` and `-link-report`, returning both
//! artifacts so the SWF comparison and the link-report comparison
//! share a single subprocess compile per case.
//!
//! The target is passed relative to the scratch workdir (the SWF
//! matrix's form): with an absolute target, ~100 pkg-staged skin
//! cases derive different staged packages and their SWFs leave the
//! pinned buckets (measured FLEX-311). The link report then spells
//! staged script names relative (`name="Main.mxml"`) where the
//! blessed reports store `<WORKDIR>/…` (collected with an absolute
//! target); [`tally_link_report`] rewrites exactly the staged
//! files' names to the `<WORKDIR>/…` spelling before comparing —
//! same file, invocation-form spelling, nothing else normalized.

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "parity staging: fail loudly on bugs, like the matrix tests"
)]

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::corpus::Case;

/// Outcome of staging + compiling one blessed case.
pub enum CompileOutcome {
    /// Compile succeeded; artifacts read and scratch dir removed.
    /// `workdir` is the removed scratch path, kept for link-report
    /// canonicalization (`<WORKDIR>` substitution).
    Ready {
        swf: Vec<u8>,
        link_report: String,
        workdir: String,
        /// Workdir-relative paths of every staged file (including
        /// the main source), for the link-report name spelling
        /// rewrite in [`tally_link_report`].
        staged_rels: Vec<String>,
    },
    /// The `mxmlc` subprocess exited non-zero.
    Failed { exit: Option<i32>, stderr: String },
    /// The case never reached compilation; row suffix shared by
    /// both matrices (`NO-SPEC-SRC`, `MISSING-SRC …`,
    /// `STAGING-ERROR …`).
    Missing(String),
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

fn scratch(case: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mxmlc-parity-{case}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

/// Stage one case into `dir` per its corpus plan (or single-file when
/// the blessed dir has no matching corpus row); returns the staged
/// main-source rel path and every staged file's rel path.
fn stage_case_files(
    dir: &Path,
    case: Option<&Case>,
    src: &Path,
    sdk_src: &Path,
) -> Result<(String, Vec<String>), String> {
    if let Some(case) = case {
        let mut rels = Vec::new();
        for (from, dest) in &case.staged_files(sdk_src)? {
            let to = dir.join(dest);
            if let Some(parent) = to.parent() {
                std::fs::create_dir_all(parent).expect("stage parent dir");
            }
            std::fs::copy(from, &to).expect("stage target");
            rels.push(dest.clone());
        }
        Ok((case.staged_rel_src(), rels))
    } else {
        let base = src.file_name().unwrap().to_string_lossy().into_owned();
        std::fs::copy(src, dir.join(&base)).expect("stage target");
        Ok((base.clone(), vec![base]))
    }
}

/// Stage `case` (per `corpus_case`'s plan) and compile it once with
/// `-link-report` + `-output`; the target is passed relative to the
/// scratch workdir and `-source-path+=` entries absolute, from the
/// scratch workdir (the staging layout both matrices blessed with).
#[must_use]
pub fn compile_blessed_case(
    case: &str,
    cases_root: &Path,
    sdk_src: &Path,
    flex_home: &str,
    exe: &Path,
    corpus_case: Option<&Case>,
) -> CompileOutcome {
    let case_dir = cases_root.join(case);
    let Some(src_rel) = spec_src(&case_dir) else {
        return CompileOutcome::Missing("NO-SPEC-SRC".to_string());
    };
    let src = sdk_src.join(&src_rel);
    if !src.is_file() {
        return CompileOutcome::Missing(format!("MISSING-SRC {src_rel}"));
    }
    let dir = scratch(case);
    let (staged_rel, staged_rels) = match stage_case_files(&dir, corpus_case, &src, sdk_src) {
        Ok(pair) => pair,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&dir);
            return CompileOutcome::Missing(format!("STAGING-ERROR {e}"));
        }
    };
    let mut pargs = vec![
        format!("-link-report={}", dir.join("link-report.xml").display()),
        format!("-output={}", dir.join("output.swf").display()),
    ];
    if let Some(corpus_case) = corpus_case {
        for entry in corpus_case.source_path_entries() {
            pargs.push(format!("-source-path+={}", dir.join(entry).display()));
        }
    }
    pargs.push(staged_rel);
    let out = Command::new(exe)
        .arg("mxmlc")
        .current_dir(&dir)
        .env("FLEX_HOME", flex_home)
        .args(pargs)
        .output()
        .expect("run mxmlc");
    if !out.status.success() {
        let failed = CompileOutcome::Failed {
            exit: out.status.code(),
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        };
        let _ = std::fs::remove_dir_all(&dir);
        return failed;
    }
    let swf = std::fs::read(dir.join("output.swf")).unwrap_or_default();
    let link_report = std::fs::read_to_string(dir.join("link-report.xml")).unwrap_or_default();
    let workdir = dir.to_string_lossy().into_owned();
    let _ = std::fs::remove_dir_all(&dir);
    CompileOutcome::Ready {
        swf,
        link_report,
        workdir,
        staged_rels,
    }
}

/// One case's tallies for both matrices, plus one row per matrix.
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent SWF parity buckets plus link-report fidelities, one flag each"
)]
#[derive(Default)]
pub struct CaseTally {
    pub byte_identical: bool,
    pub tag_stream: bool,
    pub allow_listed: bool,
    pub divergent: bool,
    pub exact: bool,
    pub structural: bool,
    pub no_report: bool,
    pub swf_row: String,
    pub link_row: String,
}

impl CaseTally {
    /// Never compiled (missing spec/source/staging): SWF-divergent,
    /// link-missing, same suffix row in both sections.
    fn missing(case: &str, suffix: &str) -> Self {
        Self {
            divergent: true,
            swf_row: format!("{case}: {suffix}"),
            link_row: format!("{case}: {suffix}"),
            ..Self::default()
        }
    }

    /// Subprocess exited non-zero: SWF NO-OUTPUT (divergent) and
    /// link NO-REPORT, same exit/stderr rendering as both matrices.
    fn failed(case: &str, exit: Option<i32>, stderr: &str) -> Self {
        let detail = stderr.trim().replace('\n', " | ");
        Self {
            divergent: true,
            no_report: true,
            swf_row: format!("{case}: NO-OUTPUT exit={exit:?} stderr={detail}"),
            link_row: format!("{case}: NO-REPORT exit={exit:?} stderr={detail}"),
            ..Self::default()
        }
    }
}

/// Compile one blessed case once; tally its SWF and link report.
/// (The two matrices' former per-case arms, unchanged.)
#[must_use]
pub fn check_case(
    case: &str,
    cases_root: &Path,
    sdk_src: &Path,
    flex_home: &str,
    exe: &Path,
    corpus_case: Option<&crate::corpus::Case>,
) -> CaseTally {
    match compile_blessed_case(case, cases_root, sdk_src, flex_home, exe, corpus_case) {
        CompileOutcome::Missing(suffix) => CaseTally::missing(case, &suffix),
        CompileOutcome::Failed { exit, stderr } => CaseTally::failed(case, exit, &stderr),
        CompileOutcome::Ready {
            swf: ours,
            link_report: got_raw,
            workdir,
            staged_rels,
        } => {
            let mut tally = CaseTally::default();
            tally_swf(&mut tally, case, &ours, cases_root);
            tally_link_report(
                &mut tally,
                case,
                &got_raw,
                &workdir,
                &staged_rels,
                cases_root,
                flex_home,
            );
            tally
        }
    }
}

/// SWF bucket + row for one compiled case (former swf_parity arms).
fn tally_swf(tally: &mut CaseTally, case: &str, ours: &[u8], cases_root: &Path) {
    let blessed = std::fs::read(cases_root.join(case).join("output.swf")).unwrap_or_default();
    match crate::swf_parity::compare_swf(ours, &blessed) {
        crate::swf_parity::SwfParity::ByteIdentical => {
            tally.byte_identical = true;
            tally.tag_stream = true;
            tally.allow_listed = true;
            tally.swf_row = format!("{case}: byte-identical");
        }
        crate::swf_parity::SwfParity::AllowListed { applied } => {
            tally.tag_stream = true;
            tally.allow_listed = true;
            tally.swf_row = format!("{case}: allow-listed [{}]", applied.join(","));
        }
        crate::swf_parity::SwfParity::Divergent { kind, detail } => {
            // Tag-name/header divergences are not tag-stream-identical;
            // payload-only divergences outside the allow-list still are.
            tally.tag_stream = kind != "tag-names" && kind != "header" && kind != "probe";
            tally.divergent = true;
            tally.swf_row = format!("{case}: DIVERGENT {kind} {detail}");
        }
    }
}

/// Link-report fidelities + row for one compiled case (former
/// link_report_parity arms: exact then structural).
///
/// The compile used a relative target, so staged scripts are named
/// relative (`name="Main.mxml"`) where the blessed report stores
/// `<WORKDIR>/Main.mxml`: rewrite exactly the staged files' names
/// (`staged_rels`) to the blessed spelling first. Every other name
/// compares as-is (absolute scratch paths still canonicalize via
/// `workdir`), so a genuinely different script set still diverges.
fn tally_link_report(
    tally: &mut CaseTally,
    case: &str,
    got_raw: &str,
    workdir: &str,
    staged_rels: &[String],
    cases_root: &Path,
    flex_home: &str,
) {
    let want_raw =
        std::fs::read_to_string(cases_root.join(case).join("link-report.xml")).unwrap_or_default();
    let want = flex_linker::canonicalize_link_report(&want_raw, flex_home, "");
    let mut got_owned = got_raw.to_string();
    for rel in staged_rels {
        for spelling in [format!("name=\"{rel}\""), format!("name=\"./{rel}\"")] {
            got_owned = got_owned.replace(&spelling, &format!("name=\"<WORKDIR>/{rel}\""));
        }
    }
    let got = flex_linker::canonicalize_link_report(&got_owned, flex_home, workdir);
    // The blessed file stores `<WORKDIR>` for the staged absolute path;
    // our side normalized the same scratch dir, so compare directly.
    let exact_div = flex_linker::first_divergence(&want, &got, flex_linker::ReportFidelity::Exact);
    let structural_div =
        flex_linker::first_divergence(&want, &got, flex_linker::ReportFidelity::Structural);
    match (&exact_div, &structural_div) {
        (None, None) => {
            tally.exact = true;
            tally.structural = true;
            tally.link_row = format!("{case}: exact");
        }
        (Some(_), None) => {
            tally.structural = true;
            tally.link_row = format!("{case}: structural-only");
        }
        (Some(e), Some(s)) => {
            let first = if e == s {
                e.clone()
            } else {
                format!("{s} // exact also: {e}")
            };
            tally.link_row = format!("{case}: DIVERGE {first}");
        }
        (None, Some(s)) => {
            tally.link_row = format!("{case}: UNEXPECTED structural<{s}");
        }
    }
}
