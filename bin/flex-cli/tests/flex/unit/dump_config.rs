//! `flex dump-config -o <file>`: same translation table as
//! `build` (minus the SWF `--output`, which `-o` replaces here),
//! so the dump file, stdout, stderr and exit code match the
//! equivalent `mxmlc --dump-config=<file>` invocation byte for
//! byte — including the pipeline's dump-then-proceed semantics
//! (verified against the live pipeline: a valid target still
//! compiles, a missing target file still errors after the dump,
//! and a targetless invocation is rejected before any dump).

use super::{
    exit_n, flex_base, masked_tag_dump, mxmlc_base, run_flex, run_flex_strs, run_mxmlc, scratch,
    stdout_modulo_byte_counts, write_file,
};

fn to_owned(args: &[&str]) -> Vec<String> {
    args.iter().map(std::string::ToString::to_string).collect()
}

#[test]
fn translate_dump_config_full_flag_table() {
    let owned = to_owned(&[
        "dump-config",
        "-o",
        "dump.xml",
        "--flexlib",
        "/fw",
        "--configname",
        "flex",
        "--load-config",
        "cfg.xml",
        "--project",
        "flex.toml",
        "--target-player",
        "27.0",
        "--debug",
        "--source-path",
        "src",
        "--library-path",
        "libs",
        "--diagnostics-format",
        "json",
        "--target",
        "a=A.swf",
        "Main.as",
    ]);
    let argv = flex_cli::flex::translate(&owned).expect("translate flex argv");
    assert_eq!(
        argv,
        [
            "--load-config=cfg.xml",
            "--project=flex.toml",
            "--flexlib=/fw",
            "--configname=flex",
            "--dump-config=dump.xml",
            "--target-player=27.0",
            "--debug=true",
            "--source-path=src",
            "--compiler.library-path=libs",
            "--diagnostics-format=json",
            "--target=a=A.swf",
            "Main.as",
        ]
    );
}

#[test]
fn dump_config_valid_matches_mxmlc_dump_config_and_falls_through() {
    let dir = scratch("dump-valid");
    std::fs::create_dir_all(dir.join("frameworks/libs")).expect("mkdir libs");
    let src = write_file(
        &dir,
        "Solo.as",
        "package { public class Solo { public function Solo() {} } }\n",
    );
    let dump = dir.join("dump.xml");
    let dump_arg = dump.to_string_lossy().into_owned();
    let libs = dir.join("frameworks/libs").to_string_lossy().into_owned();
    let src_arg = src.to_string_lossy().into_owned();

    // Modern spellings on the flex side (`-o`, bare `--debug`,
    // `--library-path`); canonical pipeline spellings on the other.
    let mut flex_args = flex_base(&dir, "dump-config");
    flex_args.extend(to_owned(&[
        "-o",
        &dump_arg,
        "--library-path",
        &libs,
        "--target-player",
        "27.0",
        "--debug",
        &src_arg,
    ]));
    let (flex_code, flex_out, flex_err) = run_flex(&flex_args);
    assert_eq!(exit_n(flex_code), 0, "flex stderr: {flex_err}");
    let flex_dump = std::fs::read(&dump).expect("flex wrote the dump");
    let flex_swf = std::fs::read(dir.join("Solo.swf")).expect("flex fell through to compile");
    std::fs::remove_file(&dump).expect("remove flex dump");
    std::fs::remove_file(dir.join("Solo.swf")).expect("remove flex SWF");

    let mut mxmlc_args = mxmlc_base(&dir);
    mxmlc_args.extend(to_owned(&[
        &format!("--dump-config={dump_arg}"),
        "--compiler.library-path",
        &libs,
        "--target-player",
        "27.0",
        "--debug=true",
        &src_arg,
    ]));
    let (mx_code, mx_out, mx_err) = run_mxmlc(&mxmlc_args);
    assert_eq!(exit_n(mx_code), 0, "mxmlc stderr: {mx_err}");
    let mx_dump = std::fs::read(&dump).expect("mxmlc wrote the dump");
    let mx_swf = std::fs::read(dir.join("Solo.swf")).expect("mxmlc wrote the SWF");

    assert_eq!(exit_n(flex_code), exit_n(mx_code), "exit parity");
    assert_eq!(flex_err, mx_err, "stderr parity");
    assert_eq!(
        stdout_modulo_byte_counts(&flex_out),
        stdout_modulo_byte_counts(&mx_out),
        "stdout parity modulo SWF byte-count (encoder length nondeterminism)"
    );
    assert_eq!(flex_dump, mx_dump, "dump file byte parity");
    assert!(
        String::from_utf8_lossy(&flex_dump).contains("<flex-config>"),
        "dump shape"
    );
    assert_eq!(
        masked_tag_dump(&flex_swf),
        masked_tag_dump(&mx_swf),
        "masked SWF parity (dump-config falls through to compile like mxmlc)"
    );
}

#[test]
fn dump_config_missing_target_file_matches_mxmlc() {
    let dir = scratch("dump-missing");
    let missing = dir.join("Missing.as");
    let missing_arg = missing.to_string_lossy().into_owned();
    let dump = dir.join("dump.xml");
    let dump_arg = dump.to_string_lossy().into_owned();

    let mut flex_args = flex_base(&dir, "dump-config");
    flex_args.push("--diagnostics-format=text".to_string());
    flex_args.extend(to_owned(&["-o", &dump_arg, &missing_arg]));
    let (flex_code, flex_out, flex_err) = run_flex(&flex_args);
    let flex_dump = std::fs::read(&dump).expect("flex wrote the dump before failing");
    std::fs::remove_file(&dump).expect("remove flex dump");

    let mut mxmlc_args = mxmlc_base(&dir);
    mxmlc_args.extend(to_owned(&[
        &format!("--dump-config={dump_arg}"),
        &missing_arg,
    ]));
    let (mx_code, mx_out, mx_err) = run_mxmlc(&mxmlc_args);
    let mx_dump = std::fs::read(&dump).expect("mxmlc wrote the dump before failing");

    assert_eq!(exit_n(flex_code), 1, "flex stderr: {flex_err}");
    assert_eq!(exit_n(mx_code), 1, "mxmlc stderr: {mx_err}");
    assert_eq!(flex_out, mx_out, "stdout parity");
    assert_eq!(flex_err, mx_err, "stderr parity");
    assert!(flex_err.contains("cannot read"), "stderr: {flex_err}");
    assert_eq!(flex_dump, mx_dump, "dump file byte parity");
    assert!(!dir.join("Missing.swf").exists(), "wrote a SWF");
}

#[test]
fn dump_config_targetless_writes_no_dump_like_mxmlc() {
    // The pipeline validates the target before the dump side
    // effect, so a targetless dump-config writes nothing (and
    // `flex` inherits that verbatim rather than inventing
    // dump-and-stop semantics the pipeline does not have).
    let dir = scratch("dump-none");
    let dump = dir.join("dump.xml");
    let dump_arg = dump.to_string_lossy().into_owned();

    let mut flex_args = flex_base(&dir, "dump-config");
    flex_args.push("--diagnostics-format=text".to_string());
    flex_args.extend(to_owned(&["-o", &dump_arg]));
    let (flex_code, flex_out, flex_err) = run_flex(&flex_args);
    assert!(!dump.exists(), "flex targetless dump-config wrote a dump");

    let mut mxmlc_args = mxmlc_base(&dir);
    mxmlc_args.extend(to_owned(&[&format!("--dump-config={dump_arg}")]));
    let (mx_code, mx_out, mx_err) = run_mxmlc(&mxmlc_args);
    assert!(
        !dump.exists(),
        "mxmlc targetless --dump-config wrote a dump"
    );

    assert_eq!(exit_n(flex_code), 1, "flex stderr: {flex_err}");
    assert_eq!(exit_n(mx_code), 1, "mxmlc stderr: {mx_err}");
    assert_eq!(flex_out, mx_out, "stdout parity");
    assert_eq!(flex_err, mx_err, "stderr parity");
    assert!(
        flex_err.contains("a target file must be specified"),
        "stderr: {flex_err}"
    );
}

#[test]
fn dump_config_requires_output_and_help_lists_it() {
    let (code, out, err) = run_flex_strs(&["dump-config", "--flexlib", "/fw", "Main.as"]);
    assert_eq!(exit_n(code), 2, "stdout: {out}");
    assert!(out.is_empty(), "stdout: {out}");
    assert!(err.contains("--output"), "stderr: {err}");

    let (code, out, err) = run_flex_strs(&["dump-config", "--help"]);
    assert_eq!(exit_n(code), 0, "stderr: {err}");
    assert!(err.is_empty(), "stderr: {err}");
    assert!(out.contains("Usage: ashworks dump-config"), "stdout: {out}");
    for flag in ["--output", "--flexlib", "--load-config", "--target"] {
        assert!(out.contains(flag), "dump-config help missing {flag}: {out}");
    }
}
