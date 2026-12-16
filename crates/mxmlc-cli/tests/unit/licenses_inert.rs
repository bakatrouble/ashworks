//! `-licenses.license` inertness pin (FLEX-74 slice 10, §9
//! dead-arm): Java threads `licenseMap` through `compile` into
//! extensions and `getExtraSources` but never reads it in the
//! licensed arm (`CompilerAPI.java:4316-4344` keys only on
//! `licensedClassReqs`, which no Apache framework source
//! produces). The port parses the flag and never consumes it, so
//! compilation is byte-identical with and without it.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use mxmlc_cli::cli::run;

fn scratch(name: &str) -> PathBuf {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("mxmlc-lic-{name}-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("scratch");
    dir
}

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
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

/// User `[RequiresLicense]` metadata: Java's
/// `SyntaxTreeEvaluator.processLicenseMetaData`
/// (`SyntaxTreeEvaluator.java:221,531-552`) records it and the
/// `getExtraSources` arm (`CompilerAPI.java:4316-4344`) would
/// pull the handler or log `UnableToResolveClass`. The port has
/// no producer, so the metadata is ignored and the compile
/// succeeds with no handler diagnostic. This pins the current
/// documented divergence (see `docs/workflow/driver-f74-residue.md`
/// §9); it is not Java behavior.
#[test]
fn requires_license_metadata_has_no_producer() {
    let dir = scratch("meta");
    std::fs::write(
        dir.join("Solo.as"),
        "package {\n\
         [RequiresLicense(id=\"premium\", handler=\"missing.LicenseHandler\")]\n\
         public class Solo {}\n}\n",
    )
    .unwrap();
    let (code, err, swf) = compile(&dir, &[]);
    assert_eq!(code, ExitCode::SUCCESS, "{err}");
    assert!(!err.contains("RequiresLicense"), "{err}");
    assert!(!err.contains("Unable to resolve"), "{err}");
    assert!(!swf.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}
