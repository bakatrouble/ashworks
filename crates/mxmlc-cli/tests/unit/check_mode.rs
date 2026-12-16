//! `--check` parity tests: same-dir normal vs check runs through
//! [`mxmlc_cli::cli::run`]. Errors match stdout/stderr/exit exactly;
//! successes match stderr/exit modulo the output-progress line.
//! See `docs/workflow/check-mode.md` for exceptions.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use mxmlc_cli::cli::run;

fn run_cli(args: &[String]) -> (ExitCode, String, String) {
    let mut out = String::new();
    let mut err = String::new();
    let code = run(args, &mut out, &mut err);
    (code, out, err)
}

fn scratch(name: &str) -> PathBuf {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("mxmlc-check-{name}-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("minimal-flex-config.xml")
}

/// One run in `dir` (hermetic minimal config, empty frameworks dir).
fn compile(dir: &Path, file: &str, extra: &[String], check: bool) -> (ExitCode, String, String) {
    std::fs::create_dir_all(dir.join("frameworks")).ok();
    let mut args: Vec<String> = vec![
        "--flexlib".to_string(),
        dir.join("frameworks").to_string_lossy().into_owned(),
        "--load-config".to_string(),
        fixture().to_string_lossy().into_owned(),
    ];
    args.extend(extra.iter().cloned());
    if check {
        args.push("--check".to_string());
    }
    args.push(dir.join(file).to_string_lossy().into_owned());
    run_cli(&args)
}

/// Remove every output a normal compile may have written under `dir`
/// (SWFs, link report, bundle list, kept generated sources), leaving
/// only the fixture sources the test wrote.
fn clean_outputs(dir: &Path) {
    fn walk(path: &Path) {
        let Ok(entries) = std::fs::read_dir(path) else {
            return;
        };
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                let name = p.file_name().map(|n| n.to_string_lossy().into_owned());
                if name.as_deref() == Some("generated") {
                    std::fs::remove_dir_all(&p).ok();
                } else {
                    walk(&p);
                }
            } else {
                let ext = p.extension().map(|e| e.to_string_lossy().into_owned());
                let name = p.file_name().map(|n| n.to_string_lossy().into_owned());
                if ext.as_deref() == Some("swf")
                    || matches!(name.as_deref(), Some("report.xml" | "list.txt"))
                {
                    std::fs::remove_file(&p).ok();
                }
            }
        }
    }
    walk(dir);
}

/// Normal then `--check` in the same dir (identical paths, so
/// diagnostics compare byte-for-byte).
fn run_both(
    dir: &Path,
    file: &str,
    extra: &[String],
) -> ((ExitCode, String, String), (ExitCode, String, String)) {
    let normal = compile(dir, file, extra, false);
    clean_outputs(dir);
    let check = compile(dir, file, extra, true);
    (normal, check)
}

fn swfs_under(dir: &Path) -> Vec<PathBuf> {
    fn walk(path: &Path, out: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(path) else {
            return;
        };
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                walk(&p, out);
            } else if p.extension().is_some_and(|e| e == "swf") {
                out.push(p);
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, &mut out);
    out
}

/// The normal stdout without its final output-progress line.
fn normal_stdout_without_progress(stdout: &str) -> String {
    let Some(at) = stdout.rfind(".swf (") else {
        return stdout.to_string();
    };
    stdout[..stdout[..at].rfind('\n').map_or(0, |nl| nl + 1)].to_string()
}

/// Success-case parity: exit 0, identical stderr, stdout equal modulo
/// the progress line, and the check wrote no SWF.
fn assert_success_parity(
    dir: &Path,
    normal: &(ExitCode, String, String),
    check: &(ExitCode, String, String),
) {
    assert_eq!(normal.0, ExitCode::SUCCESS, "normal stderr: {}", normal.2);
    assert_eq!(check.0, ExitCode::SUCCESS, "check stderr: {}", check.2);
    assert_eq!(check.2, normal.2, "stderr parity");
    assert_eq!(
        check.1,
        normal_stdout_without_progress(&normal.1),
        "stdout parity modulo progress line"
    );
    assert!(
        swfs_under(dir).is_empty(),
        "check wrote a SWF under {}",
        dir.display()
    );
}

/// Error-case parity: exit, stdout and stderr all identical.
fn assert_error_parity(
    normal: &(ExitCode, String, String),
    check: &(ExitCode, String, String),
    code: u8,
) {
    assert_eq!(
        normal.0,
        ExitCode::from(code),
        "normal stderr: {}",
        normal.2
    );
    assert_eq!(check.0, ExitCode::from(code), "check stderr: {}", check.2);
    assert_eq!(check.1, normal.1, "stdout parity");
    assert_eq!(check.2, normal.2, "stderr parity");
    assert_eq!(
        check.2.matches("Error:").count(),
        usize::from(code),
        "exit == Error: line count"
    );
}

#[test]
fn valid_check_matches_and_writes_no_swf() {
    let dir = scratch("valid");
    std::fs::write(dir.join("Solo.as"), "package { public class Solo {} }\n").unwrap();
    let (normal, check) = run_both(&dir, "Solo.as", &[]);
    assert!(normal.1.contains(".swf ("), "normal stdout: {}", normal.1);
    assert_success_parity(&dir, &normal, &check);
}

#[test]
fn multi_error_imports_exact_parity() {
    let dir = scratch("multi-error");
    std::fs::write(
        dir.join("T.as"),
        "package {\nimport a.B;\nimport c.D;\npublic class T {}\n}\n",
    )
    .unwrap();
    let (normal, check) = run_both(&dir, "T.as", &[]);
    assert_error_parity(&normal, &check, 2);
    assert!(swfs_under(&dir).is_empty());
}

#[test]
fn mxml_unknown_components_exact_parity() {
    let dir = scratch("mxml-unknown");
    std::fs::write(
        dir.join("App.mxml"),
        "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" xmlns:s=\"library://ns.adobe.com/flex/spark\" xmlns:comps=\"comps:*\">\n  <s:Button/>\n  <comps:Widget/>\n  <comps:Gadget/>\n</s:Application>",
    )
    .unwrap();
    let (normal, check) = run_both(&dir, "App.mxml", &[]);
    assert_error_parity(&normal, &check, 2);
}

#[test]
fn swf_meta_and_background_gates_exact_parity() {
    // `[SWF(...)]` validation lives in pre-link movie validation
    // (`PreLink.swfmetadata`); check mode must surface it identically.
    let dir = scratch("swfmeta");
    std::fs::write(
        dir.join("SwfMetaApp.as"),
        "package {\n [SWF(scriptRecursionLimit=\"abc\", scriptTimeLimit=\"15\")]\n public class SwfMetaApp { public function SwfMetaApp() {} } }\n",
    )
    .unwrap();
    let (normal, check) = run_both(&dir, "SwfMetaApp.as", &[]);
    assert_error_parity(&normal, &check, 1);
    assert!(check.2.contains("Could not parse 'abc' as a number"));

    let dir = scratch("swfbg");
    std::fs::write(
        dir.join("Bg.as"),
        "package {\n [SWF(backgroundColor=\"banana\")]\n public class Bg { public function Bg() {} } }\n",
    )
    .unwrap();
    let (normal, check) = run_both(&dir, "Bg.as", &[]);
    assert_error_parity(&normal, &check, 1);
    assert!(check.2.contains("Invalid background color: banana"));
}

#[test]
fn embed_transcode_errors_exact_parity() {
    let dir = scratch("embed");
    std::fs::write(
        dir.join("Emb.as"),
        "package { [Embed(source=\"missing-xyz.png\")] public class Emb {} }\n",
    )
    .unwrap();
    let (normal, check) = run_both(&dir, "Emb.as", &[]);
    assert_error_parity(&normal, &check, 2);
}

#[test]
fn source_path_overlap_warning_parity() {
    let dir = scratch("overlap");
    std::fs::create_dir_all(dir.join("locale").join("en_US")).unwrap();
    std::fs::write(dir.join("Solo.as"), "package { public class Solo {} }\n").unwrap();
    let sub = dir
        .join("locale")
        .join("en_US")
        .to_string_lossy()
        .into_owned();
    let extra = vec![format!("-source-path+={sub}")];
    let (normal, check) = run_both(&dir, "Solo.as", &extra);
    assert_success_parity(&dir, &normal, &check);
    assert!(
        check.2.contains("Warning: Source path entry, '"),
        "{}",
        check.2
    );
}

#[test]
fn output_link_report_and_bundle_list_suppressed() {
    let dir = scratch("outputs");
    std::fs::write(dir.join("Solo.as"), "package { public class Solo {} }\n").unwrap();
    let extra = vec![
        format!("-output={}", dir.join("out.swf").display()),
        format!("-link-report={}", dir.join("report.xml").display()),
        format!("-resource-bundle-list={}", dir.join("list.txt").display()),
    ];
    let normal = compile(&dir, "Solo.as", &extra, false);
    assert_eq!(normal.0, ExitCode::SUCCESS, "{}", normal.2);
    assert!(dir.join("out.swf").exists(), "normal wrote the SWF");
    assert!(
        dir.join("report.xml").exists(),
        "normal wrote the link report"
    );
    assert!(
        dir.join("list.txt").exists(),
        "normal wrote the bundle list"
    );
    clean_outputs(&dir);
    let check = compile(&dir, "Solo.as", &extra, true);
    assert_eq!(check.0, ExitCode::SUCCESS, "{}", check.2);
    assert_eq!(check.2, normal.2);
    assert!(!dir.join("out.swf").exists(), "check wrote the SWF");
    assert!(
        !dir.join("report.xml").exists(),
        "check wrote the link report"
    );
    assert!(
        !dir.join("list.txt").exists(),
        "check wrote the bundle list"
    );
}

#[test]
fn keep_generated_sources_suppressed_in_check() {
    let dir = scratch("keepgen");
    std::fs::write(
        dir.join("App.mxml"),
        "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" xmlns:s=\"library://ns.adobe.com/flex/spark\"><s:Button label=\"hi\"/></s:Application>",
    )
    .unwrap();
    let extra = vec![
        "-keep-generated-actionscript=true".to_string(),
        format!("-output={}", dir.join("out.swf").display()),
    ];
    let normal = compile(&dir, "App.mxml", &extra, false);
    assert_eq!(normal.0, ExitCode::SUCCESS, "{}", normal.2);
    assert!(
        dir.join("generated/App-generated.as").exists(),
        "normal kept sources"
    );
    clean_outputs(&dir);
    let check = compile(&dir, "App.mxml", &extra, true);
    assert_eq!(check.0, ExitCode::SUCCESS, "{}", check.2);
    assert_eq!(check.2, normal.2);
    assert!(
        !dir.join("generated").exists(),
        "check kept generated sources"
    );
    assert!(swfs_under(&dir).is_empty(), "check wrote a SWF");
}

#[test]
fn benchmark_error_output_exact_parity() {
    // The benchmark `Files:` line is a drive-phase line and stays in
    // check mode; the error itself must match byte-for-byte.
    let dir = scratch("bench-err");
    std::fs::write(
        dir.join("SwfMetaApp.as"),
        "package {\n [SWF(scriptRecursionLimit=\"abc\")]\n public class SwfMetaApp { public function SwfMetaApp() {} } }\n",
    )
    .unwrap();
    let extra = vec!["-benchmark=true".to_string()];
    let (normal, check) = run_both(&dir, "SwfMetaApp.as", &extra);
    assert_error_parity(&normal, &check, 1);
    assert!(check.1.contains("Files: "), "check stdout: {}", check.1);
}

#[test]
fn check_flag_spellings() {
    let dir = scratch("spellings");
    std::fs::write(dir.join("Solo.as"), "package { public class Solo {} }\n").unwrap();
    for flag in ["--check", "-check", "--check=true", "-check=true"] {
        let extra = vec![flag.to_string()];
        let (code, _, err) = compile(&dir, "Solo.as", &extra, false);
        assert_eq!(code, ExitCode::SUCCESS, "{flag}: {err}");
        assert!(swfs_under(&dir).is_empty(), "{flag} wrote a SWF");
    }
    let extra = vec!["--check=false".to_string()];
    let (code, _, err) = compile(&dir, "Solo.as", &extra, false);
    assert_eq!(code, ExitCode::SUCCESS, "--check=false: {err}");
    assert!(
        !swfs_under(&dir).is_empty(),
        "--check=false must compile normally"
    );
}

#[test]
fn xfl_check_valid_and_broken_parity() {
    let dir = scratch("xfl");
    let package = dir.join("RegPkg.xfl");
    std::fs::create_dir_all(package.join("LIBRARY")).unwrap();
    std::fs::write(
        package.join("DOMDocument.xml"),
        r#"<?xml version="1.0" encoding="utf-8"?>
<DOMDocument xmlns="http://ns.adobe.com/xfl/2008/2008">
 <timelines><DOMTimeline name="Main Timeline"><layers>
  <DOMLayer name="L"><frames><DOMFrame index="0" duration="1">
   <Actionscript><script><![CDATA[stop();]]></script></Actionscript>
  </DOMFrame></frames></DOMLayer>
 </layers></DOMTimeline></timelines>
</DOMDocument>"#,
    )
    .unwrap();
    let extra = vec![format!("-output={}", dir.join("output.swf").display())];
    let normal = compile(&dir, "RegPkg.xfl", &extra, false);
    assert_eq!(normal.0, ExitCode::SUCCESS, "{}", normal.2);
    assert!(dir.join("output.swf").exists());
    std::fs::remove_file(dir.join("output.swf")).unwrap();
    let check = compile(&dir, "RegPkg.xfl", &extra, true);
    assert_eq!(check.0, ExitCode::SUCCESS, "{}", check.2);
    assert_eq!(check.2, normal.2);
    assert!(!dir.join("output.swf").exists(), "XFL check wrote a SWF");

    // Broken package: identical error in both modes.
    std::fs::create_dir_all(dir.join("Bad.xfl")).unwrap();
    let normal = compile(&dir, "Bad.xfl", &[], false);
    let check = compile(&dir, "Bad.xfl", &[], true);
    assert_eq!(normal.0, ExitCode::from(1));
    assert_eq!(check.0, normal.0);
    assert_eq!(check.1, normal.1);
    assert_eq!(check.2, normal.2);
}
