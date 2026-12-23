//! Output-path failure surface: a `-output` whose parent directory
//! does not exist fails the SWC temp-file creation. The failure is
//! reported as one clean diagnostic line on stderr and the run still
//! exits successfully; the exit-code contract is the functional part
//! locked here.

use ash_compiler::compc::args::CompcInvocation;
use ash_compiler::compc::output;

fn parse(raw: &[&str]) -> CompcInvocation {
    let owned: Vec<String> = raw.iter().map(|s| (*s).to_string()).collect();
    CompcInvocation::parse(&owned).expect("parse")
}

#[test]
fn missing_output_parent_is_unwritable() {
    let args = parse(&["-output=/nonexistent/compc-out-dir/out.swc"]);
    assert!(output::output_tmp_unwritable(&args));
    // A bare filename (no parent) and `-directory=true` are not this
    // failure surface.
    let bare = parse(&["-output=out.swc"]);
    assert!(!output::output_tmp_unwritable(&bare));
    let dir_mode = parse(&[
        "-directory=true",
        "-output=/nonexistent/compc-out-dir/out.swc",
    ]);
    assert!(!output::output_tmp_unwritable(&dir_mode));
}

#[test]
fn bad_output_diagnostic_names_the_temp_path() {
    let args = parse(&["-output=/nonexistent/compc-out-dir/out.swc"]);
    let mut stderr = String::new();
    output::emit_bad_output(&args, &mut stderr);
    assert_eq!(
        stderr,
        "error: cannot create output '/nonexistent/compc-out-dir/out.swc.tmp': \
         No such file or directory\n"
    );
    // Semantic invariants: one line, no Java exception/stack frames.
    assert_eq!(
        stderr.lines().count(),
        1,
        "single-line diagnostic: {stderr}"
    );
    for forbidden in ["java.", "FileNotFoundException", "\tat ", ".java:"] {
        assert!(
            !stderr.contains(forbidden),
            "diagnostic must not contain Java frame text {forbidden:?}: {stderr}"
        );
    }
}

#[test]
fn bad_output_run_exits_successfully() {
    // End to end through the public runner: the unwritable output
    // is reported on stderr and the exit code stays success. The
    // staged class keeps root resolution on the success path so
    // the run reaches the output check.
    let dir = std::env::temp_dir().join(format!("compc-output-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("com/acme")).expect("scratch dir");
    std::fs::write(
        dir.join("com/acme/Foo.as"),
        "package com.acme { public class Foo {} }\n",
    )
    .expect("scratch source");
    let mut stdout = String::new();
    let mut stderr = String::new();
    let code = ash_compiler::compc::run(
        &[
            "-output=/nonexistent/compc-out-dir/out.swc".to_string(),
            "-include-classes=com.acme.Foo".to_string(),
            format!("-source-path={}", dir.display()),
        ],
        &mut stdout,
        &mut stderr,
    );
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(code, std::process::ExitCode::SUCCESS);
    assert!(
        stderr.contains("out.swc.tmp"),
        "temp path on stderr: {stderr}"
    );
}
