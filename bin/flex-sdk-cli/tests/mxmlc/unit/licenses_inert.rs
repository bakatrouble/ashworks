//! `-licenses.license` inertness pin (FLEX-74 slices 10/14, §9):
//! Java threads `licenseMap` through `compile` into extensions
//! and `getExtraSources` but never reads it in the licensed arm
//! (`CompilerAPI.java:4316-4344` keys only on
//! `licensedClassReqs`). The port parses the flag and never
//! consumes it, so compilation is byte-identical with and without
//! it. The `[RequiresLicense]` metadata arm landed in slice 14
//! (producer scrape + sweep arm + PreLink pull); the file keeps
//! its name for the flag pin.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use flex_sdk_cli::mxmlc::cli::run;

fn scratch(name: &str) -> PathBuf {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("mxmlc-lic-{name}-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("scratch");
    dir
}

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/mxmlc")
        .join("fixtures")
        .join("minimal-flex-config.xml")
}

fn compile(dir: &Path, extra: &[String]) -> (ExitCode, String, Vec<u8>) {
    std::fs::create_dir_all(dir.join("frameworks")).ok();
    let out = dir.join("output.swf");
    let mut args: Vec<String> = vec![
        "--flexlib".to_string(),
        dir.join("frameworks").to_string_lossy().into_owned(),
        "--load-config".to_string(),
        fixture().to_string_lossy().into_owned(),
        format!("-output={}", out.display()),
    ];
    args.extend(extra.iter().cloned());
    args.push(dir.join("Solo.as").to_string_lossy().into_owned());
    let mut stdout = String::new();
    let mut stderr = String::new();
    let code = run(&args, &mut stdout, &mut stderr);
    let swf = std::fs::read(&out).unwrap_or_default();
    (code, stderr, swf)
}

/// With and without `-licenses.license=<product>,<serial>`:
/// identical exit, stderr, and SWF bytes.
#[test]
fn licenses_license_flag_is_inert() {
    let plain_dir = scratch("plain");
    let licensed_dir = scratch("licensed");
    for dir in [&plain_dir, &licensed_dir] {
        std::fs::write(dir.join("Solo.as"), "package { public class Solo {} }\n").unwrap();
    }
    let expected_solo = std::fs::read(plain_dir.join("Solo.as")).unwrap();
    assert_eq!(
        expected_solo,
        std::fs::read(licensed_dir.join("Solo.as")).unwrap()
    );

    let (code_plain, err_plain, swf_plain) = compile(&plain_dir, &[]);
    let (code_lic, err_lic, swf_lic) = compile(
        &licensed_dir,
        &["--licenses.license=TestProduct,TEST-SERIAL".to_string()],
    );
    assert_eq!(code_plain, ExitCode::SUCCESS, "{err_plain}");
    assert_eq!(code_lic, ExitCode::SUCCESS, "{err_lic}");
    assert_eq!(
        err_plain, err_lic,
        "license flag must not change diagnostics"
    );
    assert!(!swf_plain.is_empty(), "plain compile produced no SWF");
    assert_eq!(swf_plain, swf_lic, "license flag must not change SWF bytes");
    let _ = std::fs::remove_dir_all(&plain_dir);
    let _ = std::fs::remove_dir_all(&licensed_dir);
}

/// User `[RequiresLicense]` metadata (slice 14): Java's
/// `SyntaxTreeEvaluator.processLicenseMetaData`
/// (`SyntaxTreeEvaluator.java:221,531-552`) records it and the
/// `getExtraSources` arm (`CompilerAPI.java:4316-4344`) pulls the
/// handler or logs `UnableToResolveClass`. With the handler
/// nowhere to be found the compile fails with that diagnostic.
#[test]
fn requires_license_missing_handler_errors() {
    let dir = scratch("meta");
    std::fs::write(
        dir.join("Solo.as"),
        "package {\n\
         [RequiresLicense(id=\"premium\", handler=\"missing.LicenseHandler\")]\n\
         public class Solo {}\n}\n",
    )
    .unwrap();
    let (code, err, _swf) = compile(&dir, &[]);
    assert_eq!(code, ExitCode::from(1), "{err}");
    // Java renders the normalized (colon-folded) handler name.
    assert!(
        err.contains(
            "Unable to resolve a class for RequiresLicense handler: missing:LicenseHandler"
        ),
        "{err}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// With a resolvable handler (a source-path class), the metadata
/// compiles quietly — handler pulled, no diagnostic (Java
/// graph-add arm). Bare-attribute defaults resolve id/handler
/// from the annotated class (`Solo` in the global package:
/// handler `SoloLicenseHandler`, normalized `SoloLicenseHandler`).
#[test]
fn requires_license_resolvable_handler_compiles() {
    // Source-path entries resolve against the invocation cwd.
    let dir = scratch("meta-ok");
    std::fs::write(
        dir.join("Solo.as"),
        "package {\n\
         [RequiresLicense]\n\
         public class Solo {}\n}\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("SoloLicenseHandler.as"),
        "package { public class SoloLicenseHandler {} }\n",
    )
    .unwrap();
    let previous = std::env::current_dir().unwrap();
    std::env::set_current_dir(&dir).expect("chdir scratch");
    let (code, err, swf) = compile(&dir, &["-source-path=.".to_string()]);
    std::env::set_current_dir(&previous).expect("restore cwd");
    assert_eq!(code, ExitCode::SUCCESS, "{err}");
    assert!(!err.contains("RequiresLicense"), "{err}");
    assert!(!swf.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}
