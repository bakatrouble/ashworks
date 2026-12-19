//! FLEX-2 library equivalence: `flex library` (the modern compc
//! front end) translates to the `compc` pipeline argv and
//! delegates through the facade (`TargetKind::Library`), so exit
//! codes, streams and SWC contents match the equivalent direct
//! `flex_compiler::compc::run` invocation on the same hermetic fixture.
//! SWC equality is judged per zip entry (names equal, non-SWF
//! entries byte-equal, `library.swf` equal under the masked tag
//! dump) because raw archive bytes carry zip timestamps.

use std::io::Read as _;
use std::path::{Path, PathBuf};

use flex_compiler::compc::run as run_compc;

use super::{exit_n, masked_tag_dump, run_flex, scratch, write_file};

fn to_owned(args: &[&str]) -> Vec<String> {
    args.iter().map(std::string::ToString::to_string).collect()
}

fn run_compc_strs(args: &[String]) -> (std::process::ExitCode, String, String) {
    let mut out = String::new();
    let mut err = String::new();
    let code = run_compc(args, &mut out, &mut err);
    (code, out, err)
}

/// Hermetic library fixture (the facade library test's shape):
/// a flexlib dir whose default config resolves, plus one source
/// class under a source-path root.
fn library_fixture(dir: &Path) -> (PathBuf, PathBuf) {
    let flexlib = dir.join("flexlib");
    std::fs::create_dir_all(flexlib.join("libs")).expect("mkdir flexlib/libs");
    std::fs::write(
        flexlib.join("flex-config.xml"),
        "<flex-config><compiler><strict>true</strict></compiler></flex-config>",
    )
    .expect("write flex-config.xml");
    let src = dir.join("src");
    write_file(
        dir,
        "src/com/acme/Base.as",
        "package com.acme { public class Base { public function Base() {} \
         public function value():int { return 1; } } }\n",
    );
    (flexlib, src)
}

fn flexlib_arg(flexlib: &Path) -> String {
    format!("--flexlib={}", flexlib.display())
}

fn zip_entries(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).expect("open swc zip");
    let mut entries = Vec::new();
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).expect("zip entry");
        let name = entry.name().expect("entry name").into_owned();
        let mut data = Vec::new();
        entry.read_to_end(&mut data).expect("read zip entry");
        entries.push((name, data));
    }
    entries.sort_by(|a, b| a.0.cmp(&b.0));
    entries
}

#[test]
fn translate_library_full_flag_table() {
    let argv = flex_cli::flex::translate(&to_owned(&[
        "library",
        "--flexlib",
        "/fw",
        "--configname",
        "flex",
        "--load-config",
        "cfg.xml",
        "--output",
        "lib.swc",
        "--target-player",
        "27.0",
        "--compute-digest=false",
        "--debug",
        "--strict=false",
        "--omit-trace-statements=false",
        "--allow-source-path-overlap",
        "--source-path",
        "src",
        "--library-path",
        "libs",
        "--external-library-path",
        "externs",
        "--locale",
        "en_US",
        "--namespace",
        "http://e/a,manifest.xml",
        "--include-classes",
        "com.acme.Base",
        "--include-sources=src2",
        "--include-namespaces=http://e/a",
        "--include-resource-bundles=b1",
        "--include-file",
        "data.txt,assets/data.txt",
        "--include-libraries",
        "a.swc",
        "--directory=true",
        "--size-report",
        "size.txt",
        "--link-report=link.txt",
        "--keep-as3-metadata",
        "Salt",
        "--verbose-stacktraces",
        "--benchmark=false",
        "--benchmark-compiler-details",
        "2",
        "--jobs=2",
        "--incremental-cache-dir=cache",
        "--diagnostics-format",
        "json",
        "--diagnostics-output",
        "d.json",
        "--check",
    ]))
    .expect("translate flex argv");
    assert_eq!(
        argv,
        [
            "--load-config=cfg.xml",
            "--flexlib=/fw",
            "--configname=flex",
            "--output=lib.swc",
            "--target-player=27.0",
            "--compute-digest=false",
            "--debug=true",
            "--strict=false",
            "--omit-trace-statements=false",
            "--compiler.allow-source-path-overlap=true",
            "--source-path=src",
            "--compiler.library-path=libs",
            "--compiler.external-library-path=externs",
            "--locale=en_US",
            "--namespace=http://e/a,manifest.xml",
            "--include-classes=com.acme.Base",
            "--include-sources=src2",
            "--include-namespaces=http://e/a",
            "--include-resource-bundles=b1",
            "--include-file=data.txt,assets/data.txt",
            "--compiler.include-libraries=a.swc",
            "--directory=true",
            "--size-report=size.txt",
            "--link-report=link.txt",
            "--compiler.keep-as3-metadata=Salt",
            "--verbose-stacktraces=true",
            "--benchmark=false",
            "--benchmark-compiler-details=2",
            "--jobs=2",
            "--incremental-cache-dir=cache",
            "--diagnostics-format=json",
            "--diagnostics-output=d.json",
            "--check=true",
        ]
    );
}

#[test]
fn library_build_matches_compc() {
    let dir = scratch("library-build");
    let (flexlib, src) = library_fixture(&dir);
    let out = dir.join("lib.swc");
    let out_arg = out.to_string_lossy().into_owned();
    let src_arg = src.to_string_lossy().into_owned();

    let flex_args = to_owned(&[
        "library",
        &flexlib_arg(&flexlib),
        &format!("--source-path={src_arg}"),
        "--include-classes=com.acme.Base",
        &format!("--output={out_arg}"),
    ]);
    let (flex_code, flex_out, flex_err) = run_flex(&flex_args);
    assert_eq!(exit_n(flex_code), 0, "flex stderr: {flex_err}");
    let flex_swc = std::fs::read(&out).expect("flex wrote lib.swc");
    assert_eq!(&flex_swc[..4], b"PK\x03\x04", "swc is a zip archive");
    std::fs::remove_file(&out).expect("remove flex lib.swc");

    let compc_args = to_owned(&[
        &flexlib_arg(&flexlib),
        &format!("--source-path={src_arg}"),
        "--include-classes=com.acme.Base",
        &format!("--output={out_arg}"),
    ]);
    let (compc_code, compc_out, compc_err) = run_compc_strs(&compc_args);
    assert_eq!(exit_n(compc_code), 0, "compc stderr: {compc_err}");

    assert_eq!(flex_out, compc_out, "stdout parity");
    assert_eq!(flex_err, compc_err, "stderr parity");

    let compc_swc = std::fs::read(&out).expect("compc wrote lib.swc");
    let flex_entries = zip_entries(&flex_swc);
    let compc_entries = zip_entries(&compc_swc);
    let flex_names: Vec<&str> = flex_entries.iter().map(|(n, _)| n.as_str()).collect();
    let compc_names: Vec<&str> = compc_entries.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(flex_names, compc_names, "swc entry names parity");
    for ((name, flex_data), (_, compc_data)) in flex_entries.iter().zip(&compc_entries) {
        if name == "library.swf" {
            assert_eq!(
                masked_tag_dump(flex_data),
                masked_tag_dump(compc_data),
                "library.swf masked parity"
            );
        } else {
            assert_eq!(flex_data, compc_data, "{name} byte parity");
        }
    }
}

#[test]
fn library_check_matches_compc_check_and_writes_nothing() {
    let dir = scratch("library-check");
    let (flexlib, src) = library_fixture(&dir);
    let out = dir.join("lib.swc");
    let out_arg = out.to_string_lossy().into_owned();
    let src_arg = src.to_string_lossy().into_owned();

    let flex_args = to_owned(&[
        "library",
        &flexlib_arg(&flexlib),
        &format!("--source-path={src_arg}"),
        "--include-classes=com.acme.Base",
        &format!("--output={out_arg}"),
        "--check",
    ]);
    let (flex_code, flex_out, flex_err) = run_flex(&flex_args);
    assert_eq!(exit_n(flex_code), 0, "flex stderr: {flex_err}");
    assert!(!out.exists(), "flex check wrote lib.swc");

    let compc_args = to_owned(&[
        &flexlib_arg(&flexlib),
        &format!("--source-path={src_arg}"),
        "--include-classes=com.acme.Base",
        &format!("--output={out_arg}"),
        "--check",
    ]);
    let (compc_code, compc_out, compc_err) = run_compc_strs(&compc_args);
    assert_eq!(exit_n(compc_code), 0, "compc stderr: {compc_err}");
    assert_eq!(flex_out, compc_out, "stdout parity");
    assert_eq!(flex_err, compc_err, "stderr parity");
    assert!(!out.exists(), "compc check wrote lib.swc");
}

#[test]
fn library_no_includes_delegates_compc_diagnostic() {
    let dir = scratch("library-no-includes");
    let (flexlib, _) = library_fixture(&dir);
    let out_arg = dir.join("lib.swc").to_string_lossy().into_owned();

    let flex_args = to_owned(&[
        "library",
        &flexlib_arg(&flexlib),
        &format!("--output={out_arg}"),
        "--diagnostics-format=text",
    ]);
    let (flex_code, flex_out, flex_err) = run_flex(&flex_args);

    let compc_args = to_owned(&[&flexlib_arg(&flexlib), &format!("--output={out_arg}")]);
    let (compc_code, compc_out, compc_err) = run_compc_strs(&compc_args);

    assert_eq!(exit_n(flex_code), exit_n(compc_code), "exit parity");
    assert_eq!(exit_n(compc_code), 1, "compc stderr: {compc_err}");
    assert_eq!(flex_out, compc_out, "stdout parity");
    assert_eq!(flex_err, compc_err, "stderr parity");
    assert!(
        flex_err.contains("nothing was specified to be included"),
        "stderr: {flex_err}"
    );
}

#[test]
fn library_missing_output_delegates_compc_diagnostic() {
    let dir = scratch("library-no-output");
    let (flexlib, src) = library_fixture(&dir);
    let src_arg = src.to_string_lossy().into_owned();

    let flex_args = to_owned(&[
        "library",
        &flexlib_arg(&flexlib),
        &format!("--source-path={src_arg}"),
        "--include-classes=com.acme.Base",
        "--diagnostics-format=text",
    ]);
    let (flex_code, flex_out, flex_err) = run_flex(&flex_args);

    let compc_args = to_owned(&[
        &flexlib_arg(&flexlib),
        &format!("--source-path={src_arg}"),
        "--include-classes=com.acme.Base",
    ]);
    let (compc_code, compc_out, compc_err) = run_compc_strs(&compc_args);

    assert_eq!(exit_n(flex_code), exit_n(compc_code), "exit parity");
    assert_eq!(exit_n(compc_code), 1, "compc stderr: {compc_err}");
    assert_eq!(flex_out, compc_out, "stdout parity");
    assert_eq!(flex_err, compc_err, "stderr parity");
    assert!(
        flex_err.contains("configuration variable 'output' was not set"),
        "stderr: {flex_err}"
    );
}

#[test]
fn library_json_diagnostics_name_compc_tool() {
    let dir = scratch("library-json");
    let (flexlib, _) = library_fixture(&dir);
    let diag = dir.join("diag.json");
    let diag_arg = diag.to_string_lossy().into_owned();
    let out_arg = dir.join("lib.swc").to_string_lossy().into_owned();

    let flex_args = to_owned(&[
        "library",
        &flexlib_arg(&flexlib),
        &format!("--output={out_arg}"),
        "--diagnostics-format=json",
        &format!("--diagnostics-output={diag_arg}"),
    ]);
    let (flex_code, _, flex_err) = run_flex(&flex_args);
    assert_eq!(exit_n(flex_code), 1, "flex stderr: {flex_err}");
    let doc = std::fs::read_to_string(&diag).expect("flex wrote diag.json");
    assert!(doc.contains("\"schema\": \"flex-diagnostics/1\""), "{doc}");
    assert!(doc.contains("\"name\": \"compc\""), "{doc}");
}

#[test]
fn library_help_lists_compc_surface_and_rejects_app_flags() {
    let (code, out, err) = {
        let mut o = String::new();
        let mut e = String::new();
        let c = flex_cli::flex::run(&to_owned(&["library", "--help"]), &mut o, &mut e);
        (c, o, e)
    };
    assert_eq!(exit_n(code), 0, "stderr: {err}");
    assert!(out.contains("Usage: flex library"), "stdout: {out}");
    for flag in [
        "--include-classes",
        "--include-sources",
        "--directory",
        "--size-report",
        "--compute-digest",
        "--output",
        "--check",
    ] {
        assert!(out.contains(flag), "library help missing {flag}: {out}");
    }

    // Positional targets, app-only flags and --project are
    // clap errors on the library surface (exit 2), never
    // silently dropped into the compc argv.
    for (args, needle) in [
        (vec!["library", "Main.as"], "unexpected argument 'Main.as'"),
        (
            vec!["library", "--theme=t.css"],
            "unexpected argument '--theme'",
        ),
        (
            vec!["library", "--project=flex.toml"],
            "unexpected argument '--project'",
        ),
        (
            vec!["library", "--target=a=A.swf"],
            "unexpected argument '--target'",
        ),
    ] {
        let mut o = String::new();
        let mut e = String::new();
        let c = flex_cli::flex::run(&to_owned(&args), &mut o, &mut e);
        assert_eq!(exit_n(c), 2, "argv {args:?} stdout: {o} stderr: {e}");
        assert!(o.is_empty(), "argv {args:?} stdout: {o}");
        assert!(
            e.contains(needle),
            "argv {args:?} stderr missing {needle:?}: {e}"
        );
    }
}
