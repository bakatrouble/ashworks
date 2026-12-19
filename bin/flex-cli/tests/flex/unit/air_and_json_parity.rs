//! AIR (`--air`, the `amxmlc`/`acompc` launcher variants) and
//! `--json` parity (FLEX-308 slice 6): modern invocations
//! against the legacy AIR entries
//! (`flex_compiler::mxmlc::cli::run_air` /
//! `flex_compiler::compc::run_air`, which inject
//! `+configname=air`) and against `--diagnostics-format=json`
//! on the legacy side. The AIR fixtures make the two config
//! presets distinguishable: `flex-config.xml` is garbage, so
//! only the `air` preset can succeed (plus a no-`--air`
//! control proving the failure side).

use std::io::Read as _;
use std::path::{Path, PathBuf};

use super::{
    exit_n, fixture_config, flex_base, masked_tag_dump, mxmlc_base, run_flex, scratch,
    stdout_modulo_byte_counts, write_file,
};

fn to_owned(args: &[&str]) -> Vec<String> {
    args.iter().map(std::string::ToString::to_string).collect()
}

fn run_air_app(args: &[String]) -> (std::process::ExitCode, String, String) {
    let mut out = String::new();
    let mut err = String::new();
    let code = flex_compiler::mxmlc::cli::run_air(args, &mut out, &mut err);
    (code, out, err)
}

fn run_air_lib(args: &[String]) -> (std::process::ExitCode, String, String) {
    let mut out = String::new();
    let mut err = String::new();
    let code = flex_compiler::compc::run_air(args, &mut out, &mut err);
    (code, out, err)
}

/// Scratch flexlib whose `air-config.xml` is the hermetic
/// minimal config while `flex-config.xml` is unparseable:
/// only the AIR preset can load.
fn air_flexlib(dir: &Path) -> PathBuf {
    let flexlib = dir.join("frameworks");
    std::fs::create_dir_all(flexlib.join("libs")).expect("mkdir libs");
    let minimal = std::fs::read_to_string(fixture_config()).expect("minimal config");
    std::fs::write(flexlib.join("air-config.xml"), minimal).expect("air config");
    std::fs::write(flexlib.join("flex-config.xml"), "this is not xml <<<").expect("bad config");
    flexlib
}

#[test]
fn build_air_matches_amxmlc() {
    let dir = scratch("air-build");
    let flexlib = air_flexlib(&dir);
    let src = write_file(
        &dir,
        "Solo.as",
        "package { public class Solo { public function Solo() {} } }\n",
    );
    let out = dir.join("Solo.swf");
    let flexlib_arg = flexlib.to_string_lossy().into_owned();
    let out_arg = out.to_string_lossy().into_owned();
    let src_arg = src.to_string_lossy().into_owned();

    // Control: without --air the garbage flex preset fails.
    let (code_bad, _o, _e) = run_flex(&to_owned(&[
        "build",
        "--flexlib",
        &flexlib_arg,
        "--output",
        &out_arg,
        &src_arg,
    ]));
    assert_ne!(
        exit_n(code_bad),
        0,
        "no-air control must fail on garbage flex-config"
    );

    let (code_m, out_m, err_m) = run_flex(&to_owned(&[
        "build",
        "--air",
        "--flexlib",
        &flexlib_arg,
        "--output",
        &out_arg,
        &src_arg,
    ]));
    assert_eq!(exit_n(code_m), 0, "flex stderr: {err_m}");
    let modern_swf = std::fs::read(&out).expect("modern SWF");
    std::fs::remove_file(&out).expect("remove modern SWF");

    let (code_l, out_l, err_l) = run_air_app(&to_owned(&[
        "--flexlib",
        &flexlib_arg,
        "--output",
        &out_arg,
        &src_arg,
    ]));
    assert_eq!(exit_n(code_l), 0, "legacy stderr: {err_l}");
    let legacy_swf = std::fs::read(&out).expect("legacy SWF");

    assert_eq!(exit_n(code_m), exit_n(code_l));
    assert_eq!(err_m, err_l);
    assert_eq!(
        stdout_modulo_byte_counts(&out_m),
        stdout_modulo_byte_counts(&out_l)
    );
    assert_eq!(masked_tag_dump(&modern_swf), masked_tag_dump(&legacy_swf));
}

#[test]
fn check_air_matches_amxmlc_check() {
    let dir = scratch("air-check");
    let flexlib = air_flexlib(&dir);
    let src = write_file(
        &dir,
        "Solo.as",
        "package { public class Solo { public function Solo() {} } }\n",
    );
    let flexlib_arg = flexlib.to_string_lossy().into_owned();
    let src_arg = src.to_string_lossy().into_owned();

    let (code_m, out_m, err_m) = run_flex(&to_owned(&[
        "check",
        "--air",
        "--flexlib",
        &flexlib_arg,
        &src_arg,
    ]));
    let (code_l, out_l, err_l) =
        run_air_app(&to_owned(&["--check", "--flexlib", &flexlib_arg, &src_arg]));
    assert_eq!(exit_n(code_m), exit_n(code_l));
    assert_eq!(exit_n(code_m), 0, "flex stderr: {err_m}");
    assert_eq!(out_m, out_l);
    assert_eq!(err_m, err_l);
    assert!(!dir.join("Solo.swf").exists(), "check wrote a SWF");
}

fn zip_entries(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).expect("open swc");
    let mut entries = Vec::new();
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).expect("zip entry");
        let name = entry.name().expect("entry name").into_owned();
        let mut data = Vec::new();
        entry.read_to_end(&mut data).expect("read entry");
        entries.push((name, data));
    }
    entries.sort_by(|a, b| a.0.cmp(&b.0));
    entries
}

#[test]
fn library_air_matches_acompc() {
    let dir = scratch("air-library");
    let flexlib = air_flexlib(&dir);
    write_file(
        &dir,
        "src/com/acme/Base.as",
        "package com.acme { public class Base { public function Base() {} \
         public function value():int { return 1; } } }\n",
    );
    let src_root = dir.join("src").display().to_string();
    let flexlib_arg = flexlib.to_string_lossy().into_owned();
    let out_swc = dir.join("lib.swc").display().to_string();

    let (code_m, out_m, err_m) = run_flex(&to_owned(&[
        "library",
        "--air",
        "--flexlib",
        &flexlib_arg,
        "--output",
        &out_swc,
        "--source-path",
        &src_root,
        "--include-classes",
        "com.acme.Base",
    ]));
    assert_eq!(exit_n(code_m), 0, "flex stderr: {err_m}");
    let modern_swc = std::fs::read(dir.join("lib.swc")).expect("modern SWC");
    std::fs::remove_file(dir.join("lib.swc")).expect("remove modern SWC");

    let (code_l, out_l, err_l) = run_air_lib(&to_owned(&[
        "--flexlib",
        &flexlib_arg,
        "--output",
        &out_swc,
        "--source-path",
        &src_root,
        "--include-classes",
        "com.acme.Base",
    ]));
    assert_eq!(exit_n(code_l), 0, "legacy stderr: {err_l}");
    let legacy_swc = std::fs::read(dir.join("lib.swc")).expect("legacy SWC");

    assert_eq!(exit_n(code_m), exit_n(code_l));
    assert_eq!(out_m, out_l);
    assert_eq!(err_m, err_l);
    let modern_entries = zip_entries(&modern_swc);
    let legacy_entries = zip_entries(&legacy_swc);
    let names = |entries: &Vec<(String, Vec<u8>)>| {
        entries.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>()
    };
    assert_eq!(names(&modern_entries), names(&legacy_entries));
    for ((name, modern_bytes), (_n, legacy_bytes)) in
        modern_entries.iter().zip(legacy_entries.iter())
    {
        if name == "library.swf" {
            assert_eq!(
                masked_tag_dump(modern_bytes),
                masked_tag_dump(legacy_bytes),
                "library.swf parity"
            );
        } else {
            assert_eq!(modern_bytes, legacy_bytes, "{name} parity");
        }
    }
}

#[test]
fn explicit_configname_wins_over_air() {
    // Both presets valid but different: --configname=flex must
    // select flex-config.xml even with --air present (the
    // launcher's user-configname rule). The flex preset here
    // is valid, so both the explicit-modern and legacy
    // user-configname runs succeed identically.
    let dir = scratch("air-explicit");
    let flexlib = dir.join("frameworks");
    std::fs::create_dir_all(flexlib.join("libs")).expect("mkdir libs");
    let minimal = std::fs::read_to_string(fixture_config()).expect("minimal config");
    std::fs::write(flexlib.join("flex-config.xml"), &minimal).expect("flex config");
    std::fs::write(flexlib.join("air-config.xml"), &minimal).expect("air config");
    let src = write_file(
        &dir,
        "Solo.as",
        "package { public class Solo { public function Solo() {} } }\n",
    );
    let flexlib_arg = flexlib.to_string_lossy().into_owned();
    let src_arg = src.to_string_lossy().into_owned();
    let out_arg = dir.join("Solo.swf").display().to_string();

    let (code_m, _out_m, err_m) = run_flex(&to_owned(&[
        "build",
        "--air",
        "--configname",
        "flex",
        "--flexlib",
        &flexlib_arg,
        "--output",
        &out_arg,
        &src_arg,
    ]));
    assert_eq!(exit_n(code_m), 0, "flex stderr: {err_m}");
    std::fs::remove_file(dir.join("Solo.swf")).expect("remove");

    let (code_l, _out_l, err_l) = run_air_app(&to_owned(&[
        "--configname=flex",
        "--flexlib",
        &flexlib_arg,
        "--output",
        &out_arg,
        &src_arg,
    ]));
    assert_eq!(exit_n(code_l), 0, "legacy stderr: {err_l}");
    assert_eq!(exit_n(code_m), exit_n(code_l));
}

#[test]
fn build_json_matches_diagnostics_format_json() {
    let dir = scratch("build-json");
    let src = write_file(
        &dir,
        "T.as",
        "package {\nimport a.B;\nimport c.D;\npublic class T {}\n}\n",
    );
    let src_arg = src.to_string_lossy().into_owned();

    let mut flex_args = flex_base(&dir, "build");
    flex_args.push("--json".to_string());
    flex_args.push(src_arg.clone());
    let (code_m, out_m, err_m) = run_flex(&flex_args);

    let mut legacy_args = mxmlc_base(&dir);
    legacy_args.push("--diagnostics-format=json".to_string());
    legacy_args.push(src_arg);
    let mut legacy_out = String::new();
    let mut legacy_err = String::new();
    let code_l = flex_compiler::mxmlc::cli::run(&legacy_args, &mut legacy_out, &mut legacy_err);

    assert_eq!(exit_n(code_m), exit_n(code_l));
    assert_eq!(exit_n(code_m), 2);
    assert_eq!(out_m, legacy_out, "JSON documents must be identical");
    assert_eq!(err_m, legacy_err);
    // The document interleaves with the pipeline's Loading
    // line(s) on stdout (the documented default-destination
    // behaviour); parse from the first '{'.
    let start = out_m.find('{').expect("json object in stdout");
    let value: serde_json::Value = serde_json::from_str(&out_m[start..]).expect("json document");
    assert!(value.is_object());
}

#[test]
fn translate_air_and_json_rows() {
    let argv = flex_cli::flex::translate(&to_owned(&[
        "build",
        "--air",
        "--json",
        "--flexlib",
        "/fw",
        "A.as",
    ]))
    .expect("translate build --air --json");
    assert!(
        argv.contains(&"--configname=air".to_string()),
        "argv: {argv:?}"
    );
    assert!(
        argv.contains(&"--diagnostics-format=json".to_string()),
        "argv: {argv:?}"
    );

    let argv = flex_cli::flex::translate(&to_owned(&[
        "library", "--air", "--json", "--output", "lib.swc",
    ]))
    .expect("translate library --air --json");
    assert!(
        argv.contains(&"--configname=air".to_string()),
        "argv: {argv:?}"
    );
    assert!(
        argv.contains(&"--diagnostics-format=json".to_string()),
        "argv: {argv:?}"
    );

    // Explicit configname/format win over the shorthands.
    let argv = flex_cli::flex::translate(&to_owned(&[
        "build",
        "--air",
        "--configname",
        "flex",
        "--json",
        "--diagnostics-format",
        "sarif",
        "A.as",
    ]))
    .expect("translate explicit wins");
    assert!(
        argv.contains(&"--configname=flex".to_string()),
        "argv: {argv:?}"
    );
    assert!(
        !argv.contains(&"--configname=air".to_string()),
        "argv: {argv:?}"
    );
    assert!(
        argv.contains(&"--diagnostics-format=sarif".to_string()),
        "argv: {argv:?}"
    );
}

#[test]
fn lint_json_mode() {
    let dir = scratch("lint-json");
    let dirty = write_file(
        &dir,
        "Dirty.as",
        "package {\n\tpublic class A {\n\t\tpublic function f():void {\n\t\t\tvar x = 1;;\n\t\t}\n\t}\n}\n",
    );
    let _ = &dirty;
    let (code, out, err) = run_flex(&[
        "lint".into(),
        "--json".into(),
        dirty.to_string_lossy().into_owned(),
    ]);
    assert_eq!(exit_n(code), 1, "stdout: {out}");
    assert!(err.is_empty(), "stderr: {err}");
    let value: serde_json::Value = serde_json::from_str(&out).expect("json stdout");
    assert_eq!(value["tool"], "lint");
    assert_eq!(value["success"], false);
    assert_eq!(value["exit_code"], 1);
    let diagnostics = value["diagnostics"].as_array().expect("diagnostics");
    assert!(
        diagnostics
            .iter()
            .any(|d| d.as_str().is_some_and(|s| s.contains("empty-statement"))),
        "diagnostics: {diagnostics:?}"
    );
}
