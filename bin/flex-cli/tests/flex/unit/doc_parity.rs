//! `flex doc` parity (FLEX-308 slice 4): modern invocations
//! against direct `flex_asdoc::generate` runs with hand-built
//! typed configs on twin fixtures; exit codes, streams
//! (paths masked) and output trees must match. Outcome
//! rendering in the legacy helper mirrors the legacy
//! adapter's mapping (see `flex-sdk-cli` `asdoc/mod.rs`); the
//! cross-adapter matrix against the real legacy binary lives
//! in that crate's suite.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use flex_asdoc::args::AsdocArgs;

use super::{exit_n, run_flex, scratch};

const WIDGET: &str = "package {\n/** Widget docs. */\npublic class Widget {\n/** Makes widgets. */\npublic function make():void {}\n}\n}\n";

const START_MESSAGE: &str = "Apache Flex ASDoc \nVersion 4.16.1 build 20171115\nCopyright 2017 The Apache Software Foundation.\n\n";
const HELP_SUFFIX: &str = "\nUse 'asdoc -help' for information about using the command line.\n";

fn fixture(tag: &str) -> (PathBuf, PathBuf) {
    let dir = scratch(tag);
    let src = dir.join("src");
    std::fs::create_dir_all(&src).expect("mkdir");
    std::fs::write(src.join("Widget.as"), WIDGET).expect("source");
    (dir, src)
}

/// Legacy rendering of one `generate` outcome (the adapter's
/// shapes, restated as the oracle).
fn render_legacy(
    outcome: &flex_asdoc::Outcome,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> ExitCode {
    match outcome {
        flex_asdoc::Outcome::Success => ExitCode::SUCCESS,
        flex_asdoc::Outcome::ConfigError(line) => {
            let _ = write!(stdout, "{START_MESSAGE}");
            let _ = writeln!(stderr, "{line}");
            let _ = write!(stderr, "{HELP_SUFFIX}");
            ExitCode::from(1)
        }
        flex_asdoc::Outcome::LoadError(message) => {
            let _ = writeln!(stderr, "Error: {message}");
            let _ = writeln!(stderr);
            ExitCode::from(1)
        }
        flex_asdoc::Outcome::CompileError(line) => {
            let _ = writeln!(stderr, "{line}");
            let _ = writeln!(stderr);
            ExitCode::from(1)
        }
        flex_asdoc::Outcome::Aborted(count) => {
            ExitCode::from(u8::try_from(*count).unwrap_or(u8::MAX))
        }
        flex_asdoc::Outcome::OutputError { error, warnings } => {
            let _ = writeln!(stderr, "Error: {error}");
            for warning in warnings {
                let _ = writeln!(stderr, "Warning: {warning}");
                let _ = writeln!(stderr);
            }
            ExitCode::from(1)
        }
    }
}

fn run_legacy(config: &AsdocArgs) -> (ExitCode, String, String) {
    let mut out = String::new();
    let mut err = String::new();
    let outcome = flex_asdoc::generate(config, &[], &mut out, &mut err);
    let code = render_legacy(&outcome, &mut out, &mut err);
    (code, out, err)
}

fn tree(root: &Path) -> Vec<(String, Vec<u8>)> {
    fn walk(root: &Path, dir: &Path, out: &mut Vec<(String, Vec<u8>)>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(root, &path, out);
            } else {
                let rel = path
                    .strip_prefix(root)
                    .unwrap_or(&path)
                    .to_string_lossy()
                    .into_owned();
                out.push((rel, std::fs::read(&path).expect("read output")));
            }
        }
    }
    let mut out = Vec::new();
    walk(root, root, &mut out);
    out.sort();
    out
}

fn compare(tag: &str, legacy_config: &AsdocArgs, modern: &[&str], dir_l: &Path, dir_m: &Path) {
    let (code_l, out_l, err_l) = run_legacy(legacy_config);
    let argv: Vec<String> = modern
        .iter()
        .map(|a| {
            a.replace("{SRC_L}", &dir_l.join("src").display().to_string())
                .replace("{SRC_M}", &dir_m.join("src").display().to_string())
                .replace("{OUT_L}", &dir_l.join("out").display().to_string())
                .replace("{OUT_M}", &dir_m.join("out").display().to_string())
        })
        .collect();
    let (code_m, out_m, err_m) = run_flex(&argv);
    assert_eq!(exit_n(code_m), exit_n(code_l), "{tag}: stderr: {err_m}");
    assert_eq!(
        out_m.replace(&dir_m.display().to_string(), "{DIR}"),
        out_l.replace(&dir_l.display().to_string(), "{DIR}"),
        "{tag} stdout"
    );
    assert_eq!(
        err_m.replace(&dir_m.display().to_string(), "{DIR}"),
        err_l.replace(&dir_l.display().to_string(), "{DIR}"),
        "{tag} stderr"
    );
    // Outputs embed absolute source paths; mask each side's
    // own scratch prefix before comparing (the trees are
    // meant to be identical modulo the fixture location).
    let masked = |dir: &Path| -> Vec<(String, Vec<u8>)> {
        tree(&dir.join("out"))
            .into_iter()
            .map(|(name, bytes)| {
                let text = String::from_utf8_lossy(&bytes)
                    .replace(&dir.display().to_string(), "{DIR}")
                    .into_bytes();
                (name, text)
            })
            .collect()
    };
    assert_eq!(masked(dir_m), masked(dir_l), "{tag} output tree");
}

#[test]
fn doc_basic_skip_xsl_matches_legacy() {
    let (dir_l, _src_l) = fixture("doc-legacy");
    let (dir_m, _src_m) = fixture("doc-modern");
    let config = AsdocArgs {
        doc_sources: vec![dir_l.join("src").display().to_string()],
        output: Some(dir_l.join("out").display().to_string()),
        skip_xsl: true,
        ..AsdocArgs::default()
    };
    compare(
        "doc-basic",
        &config,
        &[
            "doc",
            "--doc-sources",
            "{SRC_M}",
            "-o",
            "{OUT_M}",
            "--skip-xsl",
        ],
        &dir_l,
        &dir_m,
    );
}

#[test]
fn doc_html_and_titles_match_legacy() {
    let (dir_l, _src_l) = fixture("doc-html-legacy");
    let (dir_m, _src_m) = fixture("doc-html-modern");
    let config = AsdocArgs {
        doc_sources: vec![dir_l.join("src").display().to_string()],
        output: Some(dir_l.join("out").display().to_string()),
        main_title: Some("My API".to_string()),
        window_title: Some("My Window".to_string()),
        footer: Some("My Footer".to_string()),
        ..AsdocArgs::default()
    };
    compare(
        "doc-html",
        &config,
        &[
            "doc",
            "--doc-sources",
            "{SRC_M}",
            "-o",
            "{OUT_M}",
            "--main-title",
            "My API",
            "--window-title",
            "My Window",
            "--footer",
            "My Footer",
        ],
        &dir_l,
        &dir_m,
    );
}

#[test]
fn doc_config_error_matches_legacy() {
    let (dir_l, _src_l) = fixture("doc-err-legacy");
    let (dir_m, _src_m) = fixture("doc-err-modern");
    let missing_l = dir_l.join("no-templates").display().to_string();
    let config = AsdocArgs {
        doc_sources: vec![dir_l.join("src").display().to_string()],
        output: Some(dir_l.join("out").display().to_string()),
        templates_path: Some(missing_l),
        ..AsdocArgs::default()
    };
    // Templates validation message names the given path; run
    // both shapes and compare with per-dir substitution.
    let (code_l, out_l, err_l) = run_legacy(&config);
    let missing_m = dir_m.join("no-templates").display().to_string();
    let (code_m, out_m, err_m) = run_flex(&[
        "doc".into(),
        "--doc-sources".into(),
        dir_m.join("src").display().to_string(),
        "-o".into(),
        dir_m.join("out").display().to_string(),
        "--templates-path".into(),
        missing_m,
    ]);
    assert_eq!(exit_n(code_m), exit_n(code_l));
    assert_eq!(out_m, out_l);
    assert_eq!(
        err_m.replace(&dir_m.display().to_string(), "{DIR}"),
        err_l.replace(&dir_l.display().to_string(), "{DIR}")
    );
}

#[test]
fn doc_json_mode() {
    let (_dir, src) = fixture("doc-json");
    let out_dir = _dir.join("out");
    let (code, out, err) = run_flex(&[
        "doc".into(),
        "--doc-sources".into(),
        src.display().to_string(),
        "-o".into(),
        out_dir.display().to_string(),
        "--skip-xsl".into(),
        "--json".into(),
    ]);
    assert_eq!(exit_n(code), 0, "stderr: {err}");
    let value: serde_json::Value = serde_json::from_str(&out).expect("json stdout");
    assert_eq!(value["tool"], "doc");
    assert_eq!(value["success"], true);
    assert_eq!(value["outcome"], "success");
    assert_eq!(value["html"], false);
    assert!(out_dir.join("toplevel.xml").exists());
    assert!(out_dir.join("asdoc-model.json").exists());
}

#[test]
fn doc_air_sets_air_configname() {
    let (dir_l, _src_l) = fixture("doc-air-legacy");
    let (dir_m, _src_m) = fixture("doc-air-modern");
    let config = AsdocArgs {
        doc_sources: vec![dir_l.join("src").display().to_string()],
        output: Some(dir_l.join("out").display().to_string()),
        skip_xsl: true,
        configname: Some("air".to_string()),
        ..AsdocArgs::default()
    };
    compare(
        "doc-air",
        &config,
        &[
            "doc",
            "--doc-sources",
            "{SRC_M}",
            "-o",
            "{OUT_M}",
            "--skip-xsl",
            "--air",
        ],
        &dir_l,
        &dir_m,
    );
}

#[test]
fn doc_help_and_translate() {
    let (code, out, err) = run_flex(&["doc".into(), "--help".into()]);
    assert_eq!(exit_n(code), 0, "stderr: {err}");
    assert!(out.contains("Usage: flex doc"), "stdout: {out}");
    for flag in [
        "--doc-sources",
        "--doc-classes",
        "--skip-xsl",
        "--library-path",
        "--air",
        "--json",
    ] {
        assert!(out.contains(flag), "help missing {flag}: {out}");
    }
    assert!(flex_cli::flex::translate(&["doc".to_string()]).is_err());
}
