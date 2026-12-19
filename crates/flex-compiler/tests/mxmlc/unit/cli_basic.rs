//! `mxmlc-cli` CLI surface tests: exit codes and stderr markers through
//! the public [`flex_compiler::mxmlc::cli::run`], plus single-dash Java-spelling
//! acceptance.

use std::process::ExitCode;

use flex_compiler::mxmlc::cli::run;

pub(crate) fn run_to_string(args: &[&str]) -> (u8, String, String) {
    let owned: Vec<String> = args.iter().map(std::string::ToString::to_string).collect();
    let mut out = String::new();
    let mut err = String::new();
    let code = run(&owned, &mut out, &mut err);
    // ExitCode has no stable accessor: compare against known values.
    let n = if code == ExitCode::SUCCESS {
        0
    } else if code == ExitCode::from(1) {
        1
    } else {
        2
    };
    (n, out, err)
}

fn run_air_to_string(args: &[&str]) -> (u8, String, String) {
    let owned: Vec<String> = args.iter().map(std::string::ToString::to_string).collect();
    let mut out = String::new();
    let mut err = String::new();
    let code = flex_compiler::mxmlc::cli::run_air(&owned, &mut out, &mut err);
    let n = if code == ExitCode::SUCCESS {
        0
    } else if code == ExitCode::from(1) {
        1
    } else {
        2
    };
    (n, out, err)
}

#[test]
fn amxmlc_launcher_injects_air_configname_user_wins() {
    // `bin/amxmlc` = `mxmlc +configname=air "$@"`: the preset must
    // load by default, and a user configname later in argv wins
    // (Java last-set-wins; the port errors on duplicate tokens, so
    // the launcher injects only when the user named none).
    let dir = std::env::temp_dir().join(format!(
        "mxmlc-amxmlc-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos())
    ));
    let frameworks = dir.join("frameworks");
    std::fs::create_dir_all(&frameworks).expect("create frameworks");
    std::fs::write(frameworks.join("flex-config.xml"), "<flex-config/>\n").expect("flex config");
    std::fs::write(frameworks.join("air-config.xml"), "<flex-config/>\n").expect("air config");
    let flexlib = frameworks.to_string_lossy().into_owned();
    let target = dir.join("Main.mxml").to_string_lossy().into_owned();

    let (_, out, _) = run_air_to_string(&["--flexlib", &flexlib, &target]);
    assert!(
        out.contains("air-config.xml"),
        "amxmlc must load air-config.xml, stdout was: {out}"
    );
    assert!(
        !out.contains("flex-config.xml"),
        "amxmlc must not load flex-config.xml, stdout was: {out}"
    );

    let (_, out, _) = run_air_to_string(&["--flexlib", &flexlib, "+configname=flex", &target]);
    assert!(
        out.contains("flex-config.xml") && !out.contains("air-config.xml"),
        "user configname must win, stdout was: {out}"
    );

    let (_, out, _) = run_to_string(&["--flexlib", &flexlib, &target]);
    assert!(
        out.contains("flex-config.xml"),
        "plain mxmlc keeps the flex preset, stdout was: {out}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn version_prints_build_stamp_placeholder() {
    // Reference `VersionInfo.buildMessage` (4.16.1 build 20171115).
    let (code, out, _) = run_to_string(&["--version"]);
    assert_eq!(code, 0);
    assert_eq!(out, "Version 4.16.1 build 20171115\n", "stdout was: {out}");
}

#[test]
fn help_exits_zero() {
    // Reference bare `-help` (StartMessage + usage formatter).
    let (code, out, _) = run_to_string(&["--help"]);
    assert_eq!(code, 0);
    assert!(
        out.contains("Apache Flex Compiler (mxmlc)"),
        "stdout was: {out}"
    );
    assert!(out.contains("-help [keyword]"), "stdout was: {out}");
}

#[test]
fn unsupported_file_type_rejected_like_reference() {
    let (code, _, err) = run_to_string(&["Main.fxg"]);
    assert_eq!(code, 1, "stderr was: {err}");
    assert!(err.contains("Unsupported file type"), "stderr was: {err}");
}

#[test]
fn missing_target_file_exits_two() {
    let (code, _, err) = run_to_string(&["Main.mxml"]);
    // Reference `mxmlc Missing.mxml` exits 1 (one `Error:` line):
    // `Error: unable to open '…'` (binary SDK, direct probe 2026-12-11).
    assert_eq!(code, 1, "stderr was: {err}");
    assert!(err.contains("cannot read"), "stderr was: {err}");
}

#[test]
fn unknown_flag_exits_two() {
    // Reference `unknown configuration variable`, exit 1 with StartMessage
    // on stdout and the help suffix on stderr.
    let (code, out, err) = run_to_string(&["--frobnicate"]);
    assert_eq!(code, 1);
    assert!(
        out.contains("Apache Flex Compiler (mxmlc)"),
        "stdout was: {out}"
    );
    assert!(
        err.contains("unknown configuration variable 'frobnicate'"),
        "stderr was: {err}"
    );
    assert!(err.contains("Use 'mxmlc -help'"), "stderr was: {err}");
}

#[test]
fn two_file_specs_rejected_as_only_one_source() {
    // Reference `OnlyOneSource`, exit 1 with StartMessage + suffix.
    let (code, out, err) = run_to_string(&["A.mxml", "B.mxml"]);
    assert_eq!(code, 1, "stderr was: {err}");
    assert!(
        out.contains("Apache Flex Compiler (mxmlc)"),
        "stdout was: {out}"
    );
    assert!(
        err.contains("only one source is allowed in the filespec"),
        "stderr was: {err}"
    );
}

#[test]
fn missing_file_spec_rejected_as_must_specify_target() {
    // Reference `MustSpecifyTarget`, exit 1 with Loading + StartMessage.
    let (code, out, err) = run_to_string(&[]);
    assert_eq!(code, 1, "stderr was: {err}");
    assert!(
        out.contains("Apache Flex Compiler (mxmlc)"),
        "stdout was: {out}"
    );
    assert!(
        err.contains("a target file must be specified"),
        "stderr was: {err}"
    );
}

#[test]
fn single_dash_long_flags_rewritten() {
    // `-version` behaves exactly like `--version` (same exit, same bytes).
    let (single_code, single_out, _) = run_to_string(&["-version"]);
    let (double_code, double_out, _) = run_to_string(&["--version"]);
    assert_eq!((single_code, single_out), (double_code, double_out));
    // Same for `-help` / `--help`.
    let (single_code, single_out, _) = run_to_string(&["-help"]);
    let (double_code, double_out, _) = run_to_string(&["--help"]);
    assert_eq!((single_code, single_out), (double_code, double_out));
    // `-o` keeps working as the output short flag: identical behavior to
    // `--output` on the same (missing) target.
    let single = run_to_string(&["-o", "x.swf", "Missing.as"]);
    let double = run_to_string(&["--output", "x.swf", "Missing.as"]);
    assert_eq!(single, double);
    // Reference exits 1 for the unreadable target (one `Error:` line).
    assert_eq!(single.0, 1);
    assert!(
        single.2.contains("cannot read 'Missing.as'"),
        "stderr was: {}",
        single.2
    );
    // `-output=` single-dash spelling is rewritten too.
    let single = run_to_string(&["-output=x.swf", "Missing.as"]);
    assert_eq!(single, double);
}
