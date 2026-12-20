//! `flex-cli` unit tests (public API only).
//!
//! Equivalence is proven against the public `mxmlc` entry point
//! (`flex_compiler::mxmlc::cli::run`) on the same hermetic fixtures the
//! `mxmlc` suite uses: same scratch directory, same absolute
//! paths, sequential runs, outputs cleaned between runs. SWF
//! equality is judged on the masked tag dump (ProductInfo
//! `compilation_date` + DebugId masked), the same oracle
//! `mxmlc`'s multi-target tests use, because raw SWF bytes are
//! never run-to-run stable.

#![expect(
    clippy::expect_used,
    clippy::unwrap_used,
    reason = "integration test: fail loudly on bugs"
)]

mod air_and_json_parity;
mod asc_parity;
mod build_equivalence;
mod check_and_diagnostics;
mod cli_tests;
mod compiler_flags_equivalence;
mod completions;
mod debug_parity;
mod defaults_equivalence;
mod deps_locale_parity;
mod digest_catalog_mask;
mod digest_golden;
mod digest_golden_fixtures;
mod digest_parity;
mod doc_parity;
mod dump_config;
mod fmt_lint_support;
mod fmt_lint_tests;
mod font_parity;
mod format_config_tests;
mod gnu_equivalence;
mod gnu_errors;
mod help_and_translate;
mod help_parity;
mod inspect_verify;
mod legacy_forward;
mod library_equivalence;
mod lint_cli_tests;
mod lint_config_tests;
mod lint_enum_tests;
mod lint_ignore_tests;
mod lint_int_tests;
mod lint_loadfiles_tests;
mod lint_mxml_tests;
mod lint_script_tests;
mod lint_semantic_tests;
mod lint_suppress_tests;
mod par_files_tests;
mod paths_equivalence;
mod pretty_diag;
mod project_toml;
mod swc_equivalence;
mod swc_remainder_equivalence;
mod swcdepends_golden;
mod swcdepends_golden_config;
mod swcdepends_golden_fixtures;
mod xfl_project;
mod xfl_sample;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

pub(crate) fn scratch(name: &str) -> PathBuf {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("flex-cli-unit-{name}-{}-{n}", std::process::id()));
    std::fs::create_dir_all(dir.join("frameworks")).expect("create scratch dir");
    dir
}

/// The hermetic minimal config, shared with the mxmlc suite in
/// the `flex-compiler` crate (single fixture, no second copy to
/// drift; moved with the orchestration).
pub(crate) fn fixture_config() -> PathBuf {
    manifest_dir().join("../../crates/compiler/tests/mxmlc/fixtures/minimal-flex-config.xml")
}

/// Base argv (hermetic frameworks dir + minimal config) for one
/// `flex` subcommand invocation.
pub(crate) fn flex_base(dir: &Path, subcommand: &str) -> Vec<String> {
    vec![
        subcommand.to_string(),
        "--flexlib".to_string(),
        dir.join("frameworks").to_string_lossy().into_owned(),
        "--load-config".to_string(),
        fixture_config().to_string_lossy().into_owned(),
    ]
}

/// Base argv for the equivalent direct `mxmlc` invocation.
pub(crate) fn mxmlc_base(dir: &Path) -> Vec<String> {
    vec![
        "--flexlib".to_string(),
        dir.join("frameworks").to_string_lossy().into_owned(),
        "--load-config".to_string(),
        fixture_config().to_string_lossy().into_owned(),
    ]
}

pub(crate) fn run_flex(args: &[String]) -> (ExitCode, String, String) {
    let mut out = String::new();
    let mut err = String::new();
    let code = flex_cli::flex::run(args, &mut out, &mut err);
    (code, out, err)
}

pub(crate) fn run_mxmlc(args: &[String]) -> (ExitCode, String, String) {
    let mut out = String::new();
    let mut err = String::new();
    let code = flex_compiler::mxmlc::cli::run(args, &mut out, &mut err);
    (code, out, err)
}

pub(crate) fn run_flex_strs(args: &[&str]) -> (ExitCode, String, String) {
    let owned: Vec<String> = args.iter().map(std::string::ToString::to_string).collect();
    run_flex(&owned)
}

/// `ExitCode` has no stable numeric accessor: probe the 256 values.
pub(crate) fn exit_n(code: ExitCode) -> u32 {
    (0..=255u16)
        .find(|&n| code == ExitCode::from(u8::try_from(n).unwrap_or(u8::MAX)))
        .map_or(999, u32::from)
}

/// Stdout with every `(<n> bytes)` progress-line count masked to
/// `(N bytes)`, every `<n>ms` benchmark duration masked to
/// `Nms`, and every digit run on a `Peak memory usage:` line
/// masked to `N`. Identical invocations can differ by a byte in
/// the emitted SWF length (the encoder's pre-existing
/// nondeterminism —), by
/// wall-clock durations (real `-benchmark` timings since
///  §10), and by peak-memory readings: that line carries
/// the process peak RSS (VmHWM, integer MB), a monotonic
/// high-water mark, so the second of two in-process runs can
/// read a megabyte higher than the first under load (
/// gate finding; same treatment as durations, and the line's
/// presence/shape stays checked). Masked tag dumps remain the
/// SWF oracle.
pub(crate) fn stdout_modulo_byte_counts(stdout: &str) -> String {
    const SUFFIX: [char; 7] = [' ', 'b', 'y', 't', 'e', 's', ')'];
    let chars: Vec<char> = stdout.chars().collect();
    let mut out: Vec<char> = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i..].starts_with(&SUFFIX) {
            let mut start = out.len();
            while start > 0 && out[start - 1].is_ascii_digit() {
                start -= 1;
            }
            if start > 0 && out[start - 1] == '(' && start < out.len() {
                out.truncate(start);
                out.push('N');
            }
        } else if chars[i..].starts_with(&['m', 's']) {
            let mut start = out.len();
            while start > 0 && out[start - 1].is_ascii_digit() {
                start -= 1;
            }
            if start < out.len() {
                out.truncate(start);
                out.push('N');
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    let masked: String = out.into_iter().collect();
    masked
        .lines()
        .map(|line| {
            if line.starts_with("Peak memory usage:") {
                line.chars()
                    .fold((String::new(), false), |(mut acc, in_run), c| {
                        if c.is_ascii_digit() {
                            if in_run {
                                (acc, true)
                            } else {
                                acc.push('N');
                                (acc, true)
                            }
                        } else {
                            acc.push(c);
                            (acc, false)
                        }
                    })
                    .0
            } else {
                line.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
        + if masked.ends_with('\n') { "\n" } else { "" }
}

pub(crate) fn write_file(dir: &Path, rel: &str, text: &str) -> PathBuf {
    let path = dir.join(rel);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("mkdir");
    }
    std::fs::write(&path, text).expect("write fixture source");
    path
}

/// Tag debug dump with volatile fields masked (ProductInfo
/// compilation_date millis, DebugId bytes) — copied from the
/// `mxmlc` multi-target oracle.
pub(crate) fn masked_tag_dump(swf_bytes: &[u8]) -> Vec<String> {
    let movie = swf::decompress_swf(swf_bytes).expect("decompress output.swf");
    let movie = swf::parse_swf(&movie).expect("parse output.swf (Ruffle reader)");
    movie
        .tags
        .iter()
        .map(|tag| {
            let mut debug = format!("{tag:?}");
            if let Some(pos) = debug.find("compilation_date:") {
                let after = &debug[pos + "compilation_date:".len()..];
                let skipped = after.len() - after.trim_start().len();
                let value_start = pos + "compilation_date:".len() + skipped;
                let value_len = debug[value_start..]
                    .chars()
                    .take_while(char::is_ascii_digit)
                    .map(char::len_utf8)
                    .sum::<usize>();
                debug.replace_range(value_start..value_start + value_len, "0");
            }
            if debug.starts_with("DebugId") {
                debug = "DebugId".to_string();
            }
            debug
        })
        .collect()
}

/// Package dir at run time (`CARGO_MANIFEST_DIR` is set by cargo
/// test/nextest for the test binary; never bake it at compile time,
/// so reflink-copied target dirs reuse binaries without stale
/// checkout paths). Fallback for direct binary execution: nearest
/// cwd ancestor holding a `Cargo.toml`.
pub(crate) fn manifest_dir() -> std::path::PathBuf {
    if let Ok(dir) = std::env::var("CARGO_MANIFEST_DIR") {
        return std::path::PathBuf::from(dir);
    }
    let mut dir = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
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
