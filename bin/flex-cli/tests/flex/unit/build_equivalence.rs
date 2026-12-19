//! `flex build` equivalence: exit, stdout, stderr and masked SWF
//! output identical to the equivalent direct `mxmlc` invocation
//! (`flex_compiler::mxmlc::cli::run`) on the same fixture, same paths.

use super::{
    exit_n, flex_base, masked_tag_dump, mxmlc_base, run_flex, run_mxmlc, scratch,
    stdout_modulo_byte_counts, write_file,
};

fn to_owned(args: &[&str]) -> Vec<String> {
    args.iter().map(std::string::ToString::to_string).collect()
}

#[test]
fn build_valid_matches_mxmlc_exit_streams_and_masked_swf() {
    let dir = scratch("build-valid");
    std::fs::create_dir_all(dir.join("frameworks/libs")).expect("mkdir libs");
    let src = write_file(
        &dir,
        "Solo.as",
        "package { public class Solo { public function Solo() {} } }\n",
    );
    let out = dir.join("Solo.swf");
    let libs = dir.join("frameworks/libs").to_string_lossy().into_owned();
    let out_arg = out.to_string_lossy().into_owned();
    let src_arg = src.to_string_lossy().into_owned();

    // Modern spellings on the flex side; the canonical mxmlc
    // spellings (--compiler.library-path, --debug=true) on the
    // other. Equality proves the translation, not the spelling.
    let mut flex_args = flex_base(&dir, "build");
    flex_args.extend(to_owned(&[
        "--output",
        &out_arg,
        "--library-path",
        &libs,
        "--target-player",
        "27.0",
        "--debug",
        "--strict=true",
        "--optimize=false",
        &src_arg,
    ]));
    let (flex_code, flex_out, flex_err) = run_flex(&flex_args);
    assert_eq!(exit_n(flex_code), 0, "flex stderr: {flex_err}");
    assert!(flex_out.contains(".swf ("), "flex stdout: {flex_out}");
    let flex_swf = std::fs::read(&out).expect("flex wrote the SWF");
    std::fs::remove_file(&out).expect("remove flex SWF");

    let mut mxmlc_args = mxmlc_base(&dir);
    mxmlc_args.extend(to_owned(&[
        "--output",
        &out_arg,
        "--compiler.library-path",
        &libs,
        "--target-player",
        "27.0",
        "--debug=true",
        "--strict=true",
        "--optimize=false",
        &src_arg,
    ]));
    let (mx_code, mx_out, mx_err) = run_mxmlc(&mxmlc_args);
    assert_eq!(exit_n(mx_code), 0, "mxmlc stderr: {mx_err}");
    let mx_swf = std::fs::read(&out).expect("mxmlc wrote the SWF");

    assert_eq!(exit_n(flex_code), exit_n(mx_code), "exit parity");
    assert_eq!(flex_err, mx_err, "stderr parity");
    assert_eq!(
        stdout_modulo_byte_counts(&flex_out),
        stdout_modulo_byte_counts(&mx_out),
        "stdout parity modulo SWF byte-count (encoder length nondeterminism)"
    );
    assert_eq!(
        masked_tag_dump(&flex_swf),
        masked_tag_dump(&mx_swf),
        "masked SWF parity (modulo compilation_date/DebugId)"
    );
}

#[test]
fn build_error_matches_mxmlc_exit_and_streams() {
    let dir = scratch("build-error");
    let src = write_file(
        &dir,
        "T.as",
        "package {\nimport a.B;\nimport c.D;\npublic class T {}\n}\n",
    );
    let src_arg = src.to_string_lossy().into_owned();

    let mut flex_args = flex_base(&dir, "build");
    flex_args.push("--diagnostics-format=text".to_string());
    flex_args.push(src_arg.clone());
    let (flex_code, flex_out, flex_err) = run_flex(&flex_args);

    let mut mxmlc_args = mxmlc_base(&dir);
    mxmlc_args.push(src_arg);
    let (mx_code, mx_out, mx_err) = run_mxmlc(&mxmlc_args);

    assert_eq!(exit_n(flex_code), 2, "flex stderr: {flex_err}");
    assert_eq!(exit_n(mx_code), 2, "mxmlc stderr: {mx_err}");
    assert_eq!(
        stdout_modulo_byte_counts(&flex_out),
        stdout_modulo_byte_counts(&mx_out),
        "stdout parity modulo SWF byte-count (encoder length nondeterminism)"
    );
    assert_eq!(flex_err, mx_err, "stderr parity");
    assert!(flex_err.contains("Definition a:B could not be found."));
    assert!(flex_err.contains("Definition c:D could not be found."));
    assert!(!dir.join("T.swf").exists(), "error build wrote a SWF");
}

#[test]
fn build_multi_target_passthrough_matches_mxmlc() {
    let dir = scratch("build-multi");
    let a = write_file(
        &dir,
        "Alpha.as",
        "package { public class Alpha { public function Alpha() {} } }\n",
    );
    let b = write_file(
        &dir,
        "Beta.as",
        "package { public class Beta { public function Beta() {} } }\n",
    );
    let out_a = dir.join("Alpha.swf");
    let out_b = dir.join("Beta.swf");
    let spec_a = format!("{}={}", a.display(), out_a.display());
    let spec_b = format!("{}={}", b.display(), out_b.display());

    // One spec in space form, one in `=` form, on both sides.
    let mut flex_args = flex_base(&dir, "build");
    flex_args.extend(to_owned(&[
        "--target",
        &spec_a,
        &format!("--target={spec_b}"),
    ]));
    let (flex_code, flex_out, flex_err) = run_flex(&flex_args);
    assert_eq!(exit_n(flex_code), 0, "flex stderr: {flex_err}");
    let flex_a = std::fs::read(&out_a).expect("flex wrote Alpha.swf");
    let flex_b = std::fs::read(&out_b).expect("flex wrote Beta.swf");
    std::fs::remove_file(&out_a).expect("remove flex Alpha.swf");
    std::fs::remove_file(&out_b).expect("remove flex Beta.swf");

    let mut mxmlc_args = mxmlc_base(&dir);
    mxmlc_args.extend(to_owned(&[
        "--target",
        &spec_a,
        &format!("--target={spec_b}"),
    ]));
    let (mx_code, mx_out, mx_err) = run_mxmlc(&mxmlc_args);
    assert_eq!(exit_n(mx_code), 0, "mxmlc stderr: {mx_err}");
    let mx_a = std::fs::read(&out_a).expect("mxmlc wrote Alpha.swf");
    let mx_b = std::fs::read(&out_b).expect("mxmlc wrote Beta.swf");

    assert_eq!(exit_n(flex_code), exit_n(mx_code), "exit parity");
    assert_eq!(flex_err, mx_err, "stderr parity");
    assert_eq!(
        stdout_modulo_byte_counts(&flex_out),
        stdout_modulo_byte_counts(&mx_out),
        "stdout parity modulo SWF byte-count (encoder length nondeterminism)"
    );
    assert_eq!(
        masked_tag_dump(&flex_a),
        masked_tag_dump(&mx_a),
        "Alpha masked SWF parity"
    );
    assert_eq!(
        masked_tag_dump(&flex_b),
        masked_tag_dump(&mx_b),
        "Beta masked SWF parity"
    );
}

#[test]
fn build_two_positionals_delegates_only_one_source_rule() {
    // Pinned delegation choice: positional targets pass through as
    // mxmlc file-specs, so two of them hit the pipeline's own
    // OnlyOneSource diagnostic instead of a flex-side multi-build.
    // Multi-target builds spell --target per target (previous test).
    let dir = scratch("build-two");
    let a = write_file(&dir, "A.as", "package { public class A {} }\n");
    let b = write_file(&dir, "B.as", "package { public class B {} }\n");
    let a_arg = a.to_string_lossy().into_owned();
    let b_arg = b.to_string_lossy().into_owned();

    let mut flex_args = flex_base(&dir, "build");
    flex_args.push("--diagnostics-format=text".to_string());
    flex_args.extend(to_owned(&[&a_arg, &b_arg]));
    let (flex_code, flex_out, flex_err) = run_flex(&flex_args);

    let mut mxmlc_args = mxmlc_base(&dir);
    mxmlc_args.extend(to_owned(&[&a_arg, &b_arg]));
    let (mx_code, mx_out, mx_err) = run_mxmlc(&mxmlc_args);

    assert_eq!(exit_n(flex_code), 1, "flex stderr: {flex_err}");
    assert_eq!(exit_n(mx_code), 1, "mxmlc stderr: {mx_err}");
    assert_eq!(
        stdout_modulo_byte_counts(&flex_out),
        stdout_modulo_byte_counts(&mx_out),
        "stdout parity modulo SWF byte-count (encoder length nondeterminism)"
    );
    assert_eq!(flex_err, mx_err, "stderr parity");
    assert!(flex_err.contains("only one source is allowed in the filespec"));
}

#[test]
fn project_build_and_check_match_mxmlc() {
    // --project forwards to the pipeline's flex.toml mode: same
    // streams/exit, same output, and check composes per target.
    let dir = scratch("project");
    write_file(
        &dir,
        "Solo.as",
        "package { public class Solo { public function Solo() {} } }\n",
    );
    let toml = format!(
        "[project]\nflexlib = \"{}\"\n\n[compiler]\nload-config = [\"{}\"]\n\n[[target]]\nmain = \"Solo.as\"\noutput = \"proj.swf\"\n",
        dir.join("frameworks").display(),
        super::fixture_config().display()
    );
    let project = write_file(&dir, "flex.toml", &toml);
    let project_arg = project.to_string_lossy().into_owned();

    let flex_args = to_owned(&["build", "--project", &project_arg]);
    let (flex_code, flex_out, flex_err) = run_flex(&flex_args);
    assert_eq!(exit_n(flex_code), 0, "flex stderr: {flex_err}");
    let flex_swf = std::fs::read(dir.join("proj.swf")).expect("flex wrote proj.swf");
    std::fs::remove_file(dir.join("proj.swf")).expect("remove flex proj.swf");

    let mxmlc_args = to_owned(&["--project", &project_arg]);
    let (mx_code, mx_out, mx_err) = run_mxmlc(&mxmlc_args);
    assert_eq!(exit_n(mx_code), 0, "mxmlc stderr: {mx_err}");
    let mx_swf = std::fs::read(dir.join("proj.swf")).expect("mxmlc wrote proj.swf");
    std::fs::remove_file(dir.join("proj.swf")).expect("remove mxmlc proj.swf");

    assert_eq!(exit_n(flex_code), exit_n(mx_code), "build exit parity");
    assert_eq!(
        stdout_modulo_byte_counts(&flex_out),
        stdout_modulo_byte_counts(&mx_out),
        "build stdout parity modulo SWF byte-count"
    );
    assert_eq!(flex_err, mx_err, "build stderr parity");
    assert_eq!(
        masked_tag_dump(&flex_swf),
        masked_tag_dump(&mx_swf),
        "masked SWF parity"
    );

    let flex_args = to_owned(&["check", "--project", &project_arg]);
    let (flex_code, flex_out, flex_err) = run_flex(&flex_args);
    let mxmlc_args = to_owned(&["--project", &project_arg, "--check"]);
    let (mx_code, mx_out, mx_err) = run_mxmlc(&mxmlc_args);
    assert_eq!(exit_n(flex_code), 0, "flex check stderr: {flex_err}");
    assert_eq!(exit_n(mx_code), 0, "mxmlc check stderr: {mx_err}");
    assert_eq!(flex_out, mx_out, "check stdout parity");
    assert_eq!(flex_err, mx_err, "check stderr parity");
    assert!(
        !dir.join("proj.swf").exists(),
        "project check wrote proj.swf"
    );
}

#[test]
fn build_no_target_delegates_missing_target_rule() {
    // No positional and no --target: whatever the pipeline decides
    // (MustSpecifyTarget, or flex.toml discovery from the shared
    // cwd) is flex's answer verbatim.
    let dir = scratch("build-none");
    let mut flex_args = flex_base(&dir, "build");
    flex_args.push("--diagnostics-format=text".to_string());
    let (flex_code, flex_out, flex_err) = run_flex(&flex_args);
    let mxmlc_args = mxmlc_base(&dir);
    let (mx_code, mx_out, mx_err) = run_mxmlc(&mxmlc_args);
    assert_eq!(exit_n(flex_code), exit_n(mx_code), "exit parity");
    assert_eq!(
        stdout_modulo_byte_counts(&flex_out),
        stdout_modulo_byte_counts(&mx_out),
        "stdout parity modulo SWF byte-count (encoder length nondeterminism)"
    );
    assert_eq!(flex_err, mx_err, "stderr parity");
    assert_ne!(exit_n(flex_code), 0, "targetless build must not succeed");
}
