//! FLEX-2 SWC/RSL remainder equivalence: the tri-state toggles
//! (`--static-link-runtime-shared-libraries`,
//! `--include-inheritance-dependencies-only`, `--benchmark`)
//! plus the scalar `--resource-bundle-list` on `flex
//! build`/`check` delegate byte-identically (modulo the SWF
//! byte-count mask) to the equivalent direct `mxmlc`
//! invocation on the same hermetic fixture. `frames.frame`
//! stays unexposed (dotted-only name; rejection rows in
//! `gnu_errors.rs`). The `flex.toml` counterparts and their
//! CLI-over-project precedence are pinned at the end.

use super::{
    exit_n, fixture_config, flex_base, masked_tag_dump, mxmlc_base, run_flex, run_mxmlc, scratch,
    stdout_modulo_byte_counts, write_file,
};

fn to_owned(args: &[&str]) -> Vec<String> {
    args.iter().map(std::string::ToString::to_string).collect()
}

fn translate_ok(args: &[&str]) -> Vec<String> {
    flex_cli::flex::translate(&to_owned(args)).expect("translate flex argv")
}

#[test]
fn translate_swc_remainder_rows_match_mxmlc_canonical() {
    let cases: Vec<(&[&str], &[&str])> = vec![
        // Tri-state toggles: bare reads true, value needs
        // `=`, the space form never consumes the next token.
        (
            &["build", "--static-link-runtime-shared-libraries"],
            &["--static-link-runtime-shared-libraries=true"],
        ),
        (
            &["build", "--static-link-runtime-shared-libraries=false"],
            &["--static-link-runtime-shared-libraries=false"],
        ),
        (
            &["build", "--include-inheritance-dependencies-only"],
            &["--include-inheritance-dependencies-only=true"],
        ),
        (
            &["build", "--include-inheritance-dependencies-only=false"],
            &["--include-inheritance-dependencies-only=false"],
        ),
        (&["build", "--benchmark"], &["--benchmark=true"]),
        (&["build", "--benchmark=false"], &["--benchmark=false"]),
        (
            &["build", "--benchmark", "false", "X.as"],
            &["--benchmark=true", "false", "X.as"],
        ),
        (
            &["build", "--static-link-runtime-shared-libraries", "false"],
            &["--static-link-runtime-shared-libraries=true", "false"],
        ),
        // Scalar: space and `=` forms forward verbatim.
        (
            &["build", "--resource-bundle-list", "list.txt"],
            &["--resource-bundle-list=list.txt"],
        ),
        (
            &["build", "--resource-bundle-list=list.txt"],
            &["--resource-bundle-list=list.txt"],
        ),
        // Empty `=` on the scalar forwards verbatim (the
        // link-report String precedent; the pipeline then
        // warns `Unable to resource bundle list to .`).
        (
            &["build", "--resource-bundle-list="],
            &["--resource-bundle-list="],
        ),
    ];
    // Empty bool values reject at the flex layer (the bool
    // parser, like the other toggles).
    for flag in ["--benchmark=", "--static-link-runtime-shared-libraries="] {
        assert!(
            flex_cli::flex::translate(&to_owned(&["build", flag])).is_err(),
            "{flag} empty bool must reject"
        );
    }
    for (args, expected) in cases {
        assert_eq!(translate_ok(args).as_slice(), expected, "argv {args:?}");
    }
}

#[test]
fn translate_swc_remainder_canonical_order_after_swc_lists() {
    assert_eq!(
        translate_ok(&[
            "build",
            "X.as",
            "--benchmark",
            "--resource-bundle-list",
            "list.txt",
            "--rsl-domain",
            "a.swc,current",
            "--use-network",
            "--static-link-runtime-shared-libraries=false",
            "--include-inheritance-dependencies-only",
            "--diagnostics-format",
            "json",
        ]),
        [
            "--rsl-domain=a.swc,current",
            "--static-link-runtime-shared-libraries=false",
            "--include-inheritance-dependencies-only=true",
            "--benchmark=true",
            "--resource-bundle-list=list.txt",
            "--use-network=true",
            "--diagnostics-format=json",
            "X.as",
        ]
    );
}

/// The four remainder flags in flex bare/space forms, with
/// `list` as the resource-bundle-list path.
fn flex_remainder_args(list: &str) -> Vec<String> {
    to_owned(&[
        "--static-link-runtime-shared-libraries=false",
        "--include-inheritance-dependencies-only",
        "--benchmark",
        "--resource-bundle-list",
        list,
    ])
}

/// The same four in the canonical `=` forms `flex` emits.
fn mxmlc_remainder_args(list: &str) -> Vec<String> {
    to_owned(&[
        "--static-link-runtime-shared-libraries=false",
        "--include-inheritance-dependencies-only=true",
        "--benchmark=true",
        &format!("--resource-bundle-list={list}"),
    ])
}

#[test]
fn build_with_swc_remainder_matches_mxmlc_and_writes_list() {
    let dir = scratch("swc-remainder-build");
    let src = write_file(
        &dir,
        "Solo.as",
        "package { public class Solo { public function Solo() {} } }\n",
    );
    let out = dir.join("Solo.swf");
    let list = dir.join("bundles.txt");
    let out_arg = out.display().to_string();
    let list_arg = list.display().to_string();
    let src_arg = src.display().to_string();

    let mut flex_args = flex_base(&dir, "build");
    flex_args.extend(to_owned(&["--output", &out_arg]));
    flex_args.extend(flex_remainder_args(&list_arg));
    flex_args.push(src_arg.clone());
    let (flex_code, flex_out, flex_err) = run_flex(&flex_args);
    assert_eq!(exit_n(flex_code), 0, "flex stderr: {flex_err}");
    assert!(
        flex_out
            .lines()
            .any(|l| l.starts_with("Total time: ") && l.ends_with("ms")),
        "benchmark lines present: {flex_out}"
    );
    let flex_swf = std::fs::read(&out).expect("flex wrote the SWF");
    let flex_list = std::fs::read(&list).expect("flex wrote the bundle list");
    std::fs::remove_file(&out).expect("remove flex SWF");
    std::fs::remove_file(&list).expect("remove flex list");

    let mut mxmlc_args = mxmlc_base(&dir);
    mxmlc_args.extend(to_owned(&["--output", &out_arg]));
    mxmlc_args.extend(mxmlc_remainder_args(&list_arg));
    mxmlc_args.push(src_arg);
    let (mx_code, mx_out, mx_err) = run_mxmlc(&mxmlc_args);
    assert_eq!(exit_n(mx_code), 0, "mxmlc stderr: {mx_err}");
    let mx_swf = std::fs::read(&out).expect("mxmlc wrote the SWF");
    let mx_list = std::fs::read(&list).expect("mxmlc wrote the bundle list");

    assert_eq!(exit_n(flex_code), exit_n(mx_code), "exit parity");
    assert_eq!(flex_err, mx_err, "stderr parity");
    assert_eq!(
        stdout_modulo_byte_counts(&flex_out),
        stdout_modulo_byte_counts(&mx_out),
        "stdout parity modulo SWF byte-count and benchmark measurements (durations, peak memory)"
    );
    assert_eq!(
        masked_tag_dump(&flex_swf),
        masked_tag_dump(&mx_swf),
        "masked SWF parity (modulo compilation_date/DebugId)"
    );
    assert_eq!(flex_list, mx_list, "resource-bundle list byte parity");
}

#[test]
fn check_with_swc_remainder_matches_mxmlc_and_writes_nothing() {
    let dir = scratch("swc-remainder-check");
    let src = write_file(
        &dir,
        "Solo.as",
        "package { public class Solo { public function Solo() {} } }\n",
    );
    let list = dir.join("bundles.txt");
    let list_arg = list.display().to_string();
    let src_arg = src.display().to_string();

    let mut flex_args = flex_base(&dir, "check");
    flex_args.extend(flex_remainder_args(&list_arg));
    flex_args.push(src_arg.clone());
    let (flex_code, flex_out, flex_err) = run_flex(&flex_args);
    assert_eq!(exit_n(flex_code), 0, "flex stderr: {flex_err}");
    assert!(!list.exists(), "flex check wrote a bundle list");

    let mut mxmlc_args = mxmlc_base(&dir);
    mxmlc_args.extend(mxmlc_remainder_args(&list_arg));
    mxmlc_args.extend(to_owned(&["--check", &src_arg]));
    let (mx_code, mx_out, mx_err) = run_mxmlc(&mxmlc_args);
    assert_eq!(exit_n(mx_code), 0, "mxmlc stderr: {mx_err}");

    assert_eq!(exit_n(flex_code), exit_n(mx_code), "exit parity");
    assert_eq!(
        stdout_modulo_byte_counts(&flex_out),
        stdout_modulo_byte_counts(&mx_out),
        "stdout parity"
    );
    assert_eq!(flex_err, mx_err, "stderr parity");
    assert!(!dir.join("Solo.swf").exists(), "check wrote a SWF");
    assert!(!list.exists(), "mxmlc check wrote a bundle list");
}

#[test]
fn unwritable_resource_bundle_list_delegates_warning() {
    let dir = scratch("swc-remainder-unwritable");
    let src = write_file(
        &dir,
        "Solo.as",
        "package { public class Solo { public function Solo() {} } }\n",
    );
    let list_arg = dir.join("nodir/list.txt").display().to_string();
    let src_arg = src.display().to_string();

    let mut flex_args = flex_base(&dir, "build");
    flex_args.push("--diagnostics-format=text".to_string());
    flex_args.extend(to_owned(&["--resource-bundle-list", &list_arg, &src_arg]));
    let (flex_code, flex_out, flex_err) = run_flex(&flex_args);

    let mut mxmlc_args = mxmlc_base(&dir);
    mxmlc_args.extend(to_owned(&[
        &format!("--resource-bundle-list={list_arg}"),
        &src_arg,
    ]));
    let (mx_code, mx_out, mx_err) = run_mxmlc(&mxmlc_args);

    assert_eq!(exit_n(flex_code), 0, "flex stderr: {flex_err}");
    assert_eq!(exit_n(flex_code), exit_n(mx_code), "exit parity");
    assert_eq!(
        stdout_modulo_byte_counts(&flex_out),
        stdout_modulo_byte_counts(&mx_out),
        "stdout parity modulo SWF byte-count"
    );
    assert_eq!(flex_err, mx_err, "stderr parity");
    assert!(
        flex_err.contains("Unable to resource bundle list to"),
        "stderr: {flex_err}"
    );
}

#[test]
fn project_toml_remainder_keys_and_cli_precedence() {
    let dir = scratch("swc-remainder-project");
    let src = write_file(
        &dir,
        "Solo.as",
        "package { public class Solo { public function Solo() {} } }\n",
    );
    let src_arg = src.display().to_string();
    let toml = format!(
        "[project]\nflexlib = \"{}\"\n\n[compiler]\nload-config = [\"{}\"]\n\
         static-link-runtime-shared-libraries = true\n\
         include-inheritance-dependencies-only = true\n\
         benchmark = true\nresource-bundle-list = \"toml-list.txt\"\n\n\
         [[target]]\nmain = \"Solo.as\"\n",
        dir.join("frameworks").display(),
        fixture_config().display()
    );
    let project = write_file(&dir, "flex.toml", &toml);
    let project_arg = project.display().to_string();
    let toml_list = dir.join("toml-list.txt");

    // Project values alone: benchmark lines print and the
    // TOML list (resolved against the project dir) is written.
    let args = to_owned(&["build", "--project", &project_arg, &src_arg]);
    let (code, out, err) = run_flex(&args);
    assert_eq!(exit_n(code), 0, "project build stderr: {err}");
    assert!(
        out.lines()
            .any(|l| l.starts_with("Total time: ") && l.ends_with("ms")),
        "stdout: {out}"
    );
    assert!(toml_list.is_file(), "TOML bundle list written");
    std::fs::remove_file(&toml_list).expect("remove toml list");
    std::fs::remove_file(dir.join("Solo.swf")).expect("remove swf");

    // CLI scalars drop the project values entirely (no
    // duplicate single-set tokens reach the pipeline).
    let cli_list = dir.join("cli-list.txt");
    let cli_list_arg = cli_list.display().to_string();
    let args = to_owned(&[
        "build",
        "--project",
        &project_arg,
        "--static-link-runtime-shared-libraries=false",
        "--include-inheritance-dependencies-only=false",
        "--benchmark=false",
        "--resource-bundle-list",
        &cli_list_arg,
        &src_arg,
    ]);
    let (code, out, err) = run_flex(&args);
    assert_eq!(exit_n(code), 0, "CLI override build stderr: {err}");
    assert!(
        !out.contains("Total time:"),
        "CLI --benchmark=false won: {out}"
    );
    assert!(cli_list.is_file(), "CLI bundle list written");
    assert!(
        !toml_list.exists(),
        "project bundle list dropped when CLI sets it"
    );
}
