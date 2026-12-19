//! `flex digest` parity (FLEX-308 slice 1):
//! each modern invocation is run against the equivalent
//! legacy library invocation (`flex_digest::run` /
//! `flex_fontswf::run` over the legacy argv) on identical
//! fixtures in twin scratch dirs; exit codes, stdout/stderr
//! (paths + timing masked) and the produced artifacts
//! (SWC catalog entries, font SWF tag dumps) must match
//! semantically. Legacy spellings that exist only on the
//! legacy surface are pinned in `unrepresented_*_options` so
//! they stay listed, never silently dropped.

use std::io::Write as _;
use std::path::{Path, PathBuf};

use super::{exit_n, run_flex, scratch};

const CATALOG: &str = include_str!("fixture_catalog.xml");

fn mask_catalog_mods(catalog: &str) -> String {
    let mut out = String::with_capacity(catalog.len());
    let mut rest = catalog;
    while let Some(idx) = rest.find(" mod=\"") {
        out.push_str(&rest[..idx + " mod=\"".len()]);
        rest = &rest[idx + " mod=\"".len()..];
        let digits = rest.chars().take_while(char::is_ascii_digit).count();
        out.push_str("###");
        rest = &rest[digits..];
    }
    out.push_str(rest);
    out
}

fn write_swc(path: &Path) {
    let file = std::fs::File::create(path).expect("swc file");
    let mut zip = zip::ZipWriter::new(file);
    let when = zip::DateTime::from_date_and_time(2024, 1, 2, 3, 4, 6).expect("dos time");
    for (name, bytes) in [
        ("catalog.xml", CATALOG.as_bytes().to_vec()),
        ("library.swf", b"FAKE-LIBRARY-SWF-BYTES".to_vec()),
        ("include.txt", b"include-payload\n".to_vec()),
    ] {
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated)
            .last_modified_time(when);
        zip.start_file(name, options).expect("entry");
        zip.write_all(&bytes).expect("entry bytes");
    }
    zip.finish().expect("zip finish");
}

fn catalog_of(swc: &Path) -> String {
    let file = std::fs::File::open(swc).expect("open swc");
    let mut zip = zip::ZipArchive::new(file).expect("zip");
    let mut entry = zip.by_name("catalog.xml").expect("catalog entry");
    let mut text = String::new();
    std::io::Read::read_to_string(&mut entry, &mut text).expect("catalog bytes");
    mask_catalog_mods(&text)
}

/// Run the legacy `digest` library entry over legacy argv.
fn run_legacy_digest(dir: &Path, legacy: &[String]) -> (i32, String, String) {
    let args: Vec<std::ffi::OsString> = legacy.iter().map(std::ffi::OsString::from).collect();
    let mut out: Vec<u8> = Vec::new();
    let mut err: Vec<u8> = Vec::new();
    let mut inv = flex_cli_kit::Invocation::new(args, &mut out, &mut err);
    let _ = dir;
    let code = flex_digest::run(&mut inv).as_i32();
    (
        code,
        String::from_utf8(out).expect("utf8"),
        String::from_utf8(err).expect("utf8"),
    )
}

fn digest_fixture(tag: &str) -> (PathBuf, PathBuf, PathBuf) {
    let dir = scratch(tag);
    let swc = dir.join("a.swc");
    write_swc(&swc);
    let rsl = dir.join("rsl.bin");
    std::fs::write(&rsl, b"hello-rsl-bytes\n").expect("rsl");
    (dir, swc, rsl)
}

#[test]
fn digest_valid_update_matches_legacy() {
    let (dir_l, swc_l, rsl_l) = digest_fixture("digest-legacy");
    let (dir_m, swc_m, rsl_m) = digest_fixture("digest-modern");

    let (code_l, out_l, err_l) = run_legacy_digest(
        &dir_l,
        &[
            format!("-swc-path={}", swc_l.display()),
            rsl_l.to_string_lossy().into_owned(),
        ],
    );
    let (code_m, out_m, err_m) = run_flex(&[
        "digest".into(),
        "--swc-path".into(),
        swc_m.to_string_lossy().into_owned(),
        rsl_m.to_string_lossy().into_owned(),
    ]);
    assert_eq!(exit_n(code_m), u32::try_from(code_l).unwrap_or(99));
    assert_eq!(
        out_m.replace(&*dir_m.to_string_lossy(), "{DIR}"),
        out_l.replace(&*dir_l.to_string_lossy(), "{DIR}")
    );
    assert_eq!(err_m, err_l);
    assert_eq!(catalog_of(&swc_m), catalog_of(&swc_l));
    assert!(
        catalog_of(&swc_m).contains("signed=\"false\""),
        "default unsigned: {}",
        catalog_of(&swc_m)
    );
}

#[test]
fn digest_signed_matches_legacy() {
    let (dir_l, swc_l, rsl_l) = digest_fixture("digest-signed-legacy");
    let (_dir_m, swc_m, rsl_m) = digest_fixture("digest-signed-modern");
    let (code_l, _out_l, _err_l) = run_legacy_digest(
        &dir_l,
        &[
            format!("-swc-path={}", swc_l.display()),
            "-signed=true".into(),
            rsl_l.to_string_lossy().into_owned(),
        ],
    );
    let (code_m, _out_m, _err_m) = run_flex(&[
        "digest".into(),
        "--swc-path".into(),
        swc_m.to_string_lossy().into_owned(),
        "--signed=true".into(),
        rsl_m.to_string_lossy().into_owned(),
    ]);
    assert_eq!(exit_n(code_m), u32::try_from(code_l).unwrap_or(99));
    assert_eq!(catalog_of(&swc_m), catalog_of(&swc_l));
    assert!(catalog_of(&swc_m).contains("signed=\"true\""));
}

#[test]
fn digest_missing_swc_is_silent_success_like_legacy() {
    let (_dir, _swc, rsl) = digest_fixture("digest-missing");
    let missing = rsl.with_file_name("nope.swc");
    let (code_l, out_l, err_l) = run_legacy_digest(
        &Path::new("."),
        &[
            format!("-swc-path={}", missing.display()),
            rsl.to_string_lossy().into_owned(),
        ],
    );
    let (code_m, out_m, err_m) = run_flex(&[
        "digest".into(),
        "--swc-path".into(),
        missing.to_string_lossy().into_owned(),
        rsl.to_string_lossy().into_owned(),
    ]);
    assert_eq!(exit_n(code_m), u32::try_from(code_l).unwrap_or(99));
    assert_eq!(out_m, out_l);
    assert_eq!(err_m, err_l);
    assert_eq!(exit_n(code_m), 0);
}

#[test]
fn digest_missing_rsl_matches_legacy_error() {
    let (dir_l, swc_l, _rsl_l) = digest_fixture("digest-norsl-legacy");
    let (dir_m, swc_m, _rsl_m) = digest_fixture("digest-norsl-modern");
    let missing_l = dir_l.join("gone.bin");
    let missing_m = dir_m.join("gone.bin");
    let (code_l, out_l, err_l) = run_legacy_digest(
        &dir_l,
        &[
            format!("-swc-path={}", swc_l.display()),
            missing_l.to_string_lossy().into_owned(),
        ],
    );
    let (code_m, out_m, err_m) = run_flex(&[
        "digest".into(),
        "--swc-path".into(),
        swc_m.to_string_lossy().into_owned(),
        missing_m.to_string_lossy().into_owned(),
    ]);
    assert_eq!(exit_n(code_m), u32::try_from(code_l).unwrap_or(99));
    assert_eq!(out_m, out_l);
    assert_eq!(
        err_m.replace(&*dir_m.to_string_lossy(), "{DIR}"),
        err_l.replace(&*dir_l.to_string_lossy(), "{DIR}")
    );
    assert_eq!(exit_n(code_m), 1);
}

#[test]
fn digest_json_mode() {
    let (_dir, swc, rsl) = digest_fixture("digest-json");
    let (code, out, err) = run_flex(&[
        "digest".into(),
        "--json".into(),
        "--signed".into(),
        "--swc-path".into(),
        swc.to_string_lossy().into_owned(),
        rsl.to_string_lossy().into_owned(),
    ]);
    assert_eq!(exit_n(code), 0, "stderr: {err}");
    assert!(err.is_empty(), "stderr: {err}");
    let value: serde_json::Value = serde_json::from_str(&out).expect("json stdout");
    assert_eq!(value["tool"], "digest");
    assert_eq!(value["success"], true);
    assert_eq!(value["signed"], true);
    assert_eq!(value["updated"], true);
    assert_eq!(
        value["swc_location"].as_str().unwrap_or_default(),
        std::fs::canonicalize(&swc)
            .expect("canonical")
            .display()
            .to_string()
    );
    assert!(catalog_of(&swc).contains("signed=\"true\""));
}

#[test]
fn digest_help_and_translate() {
    let (code, out, err) = run_flex(&["digest".into(), "--help".into()]);
    assert_eq!(exit_n(code), 0, "stderr: {err}");
    assert!(out.contains("Usage: flex digest"), "stdout: {out}");
    for flag in ["--swc-path", "--signed", "--json"] {
        assert!(out.contains(flag), "help missing {flag}: {out}");
    }
    assert!(
        flex_cli::flex::translate(&[
            "digest".to_string(),
            "--swc-path".to_string(),
            "a.swc".to_string(),
            "r.bin".to_string(),
        ])
        .is_err()
    );
}

/// Legacy `digest` spellings with no modern equivalent
/// (listed explicitly; see `tool_digest` module docs).
#[test]
fn unrepresented_digest_options() {
    let unrepresented = [
        "-help [keyword] (keyword search: list/syntax/advanced/aliases/details)",
        "-version (clap --version instead; names the flex binary)",
        "+token definitions",
        "-variable+=value append spellings",
        "-digest.swc-path / -digest.rsl-file dotted flag spellings",
        "-signed false space-separated boolean (use --signed=false)",
    ];
    // Every represented legacy var has a modern spelling:
    for var in flex_digest::config::VARS {
        let represented = matches!(
            var.name,
            "digest.rsl-file" | "digest.swc-path" | "digest.signed" | "version" | "help"
        );
        assert!(represented, "unaccounted digest var {}", var.name);
    }
    assert_eq!(unrepresented.len(), 6);
}
