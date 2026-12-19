//! FLEX-2 defaults equivalence: the movie-defaults group
//! (`--use-network`, `--default-size`, `--default-background-color`,
//! `--default-script-limits`, `--default-frame-rate`) plus the
//! output scalars (`--swf-version`, `--link-report`) on `flex
//! build`/`check` delegate byte-identically (modulo the SWF
//! byte-count mask) to the equivalent direct `mxmlc` invocation
//! on the same hermetic fixture. The pair-valued flags are the
//! load-bearing cases: the pipeline flattens comma/space pieces
//! and requires exactly two, so the comma-join translation
//! replicates the space form, duplicate append, and the greedy
//! space-form token eating exactly (probed against the
//! `mxmlc-cli` binary; the greedy row below pins it). Surface
//! rejections live in `gnu_errors.rs`; help pins in
//! `gnu_equivalence.rs`.

use super::{
    exit_n, flex_base, masked_tag_dump, mxmlc_base, run_flex, run_mxmlc, scratch,
    stdout_modulo_byte_counts, write_file,
};

fn to_owned(args: &[&str]) -> Vec<String> {
    args.iter().map(std::string::ToString::to_string).collect()
}

fn translate_ok(args: &[&str]) -> Vec<String> {
    flex_cli::flex::translate(&to_owned(args)).expect("translate flex argv")
}

#[test]
fn translate_defaults_rows_match_mxmlc_canonical() {
    let cases: Vec<(&[&str], &[&str])> = vec![
        // Tri-state bool: bare reads true, value needs `=`, the
        // space form never consumes the next token.
        (&["build", "--use-network"], &["--use-network=true"]),
        (&["build", "--use-network=false"], &["--use-network=false"]),
        (
            &["build", "--use-network", "false", "X.as"],
            &["--use-network=true", "false", "X.as"],
        ),
        // Pair-valued: space and comma forms comma-join to the
        // same canonical token.
        (
            &["build", "--default-size", "800", "600"],
            &["--default-size=800,600"],
        ),
        (
            &["build", "--default-size=800,600"],
            &["--default-size=800,600"],
        ),
        (
            &["build", "--default-script-limits", "100", "60"],
            &["--default-script-limits=100,60"],
        ),
        (
            &["build", "--default-script-limits=100,60"],
            &["--default-script-limits=100,60"],
        ),
        // Single value (both forms): forwarded as one piece; the
        // pipeline's illegal-dimensions diagnostic is inherited.
        (&["build", "--default-size", "800"], &["--default-size=800"]),
        (&["build", "--default-size=800"], &["--default-size=800"]),
        // Greedy space form: the pair eats the next token exactly
        // as `mxmlc`'s identical clap shape does — the would-be
        // positional becomes the height and no target remains.
        (
            &["build", "--default-size", "800", "X.as"],
            &["--default-size=800,X.as"],
        ),
        // Duplicate occurrences append (the derive's Option<Vec>
        // shape, identical in `mxmlc`): all pieces land in the
        // one joined token, and the pipeline's flattened-piece
        // count rejects it with the same diagnostic.
        (
            &["build", "--default-size=800,600", "--default-size=900,700"],
            &["--default-size=800,600,900,700"],
        ),
        // Mixed comma+space pieces flatten the same way.
        (
            &["build", "--default-size", "800,600", "700"],
            &["--default-size=800,600,700"],
        ),
        // Scalars: space and `=` forms forward verbatim.
        (
            &["build", "--default-background-color", "0xFF0000"],
            &["--default-background-color=0xFF0000"],
        ),
        (
            &["build", "--default-frame-rate=30"],
            &["--default-frame-rate=30"],
        ),
        (&["build", "--swf-version", "27"], &["--swf-version=27"]),
        (
            &["build", "--link-report", "r.txt"],
            &["--link-report=r.txt"],
        ),
        // Empty `=` values forward verbatim (link-report keeps
        // the diagnostics-output String precedent).
        (&["build", "--default-size="], &["--default-size="]),
        (
            &["build", "--default-background-color="],
            &["--default-background-color="],
        ),
        (
            &["build", "--default-script-limits="],
            &["--default-script-limits="],
        ),
        (
            &["build", "--default-frame-rate="],
            &["--default-frame-rate="],
        ),
        (&["build", "--swf-version="], &["--swf-version="]),
        (&["build", "--link-report="], &["--link-report="]),
    ];
    // Empty bool value: clap rejects at the flex layer (the
    // bool parser, like the other toggles).
    assert!(flex_cli::flex::translate(&to_owned(&["build", "--use-network="])).is_err());
    for (args, expected) in cases {
        assert_eq!(translate_ok(args).as_slice(), expected, "argv {args:?}");
    }
}

#[test]
fn translate_defaults_canonical_order_after_swc_lists() {
    assert_eq!(
        translate_ok(&[
            "build",
            "X.as",
            "--link-report",
            "r.txt",
            "--default-size",
            "800",
            "600",
            "--externs",
            "Foo",
            "--swf-version=27",
            "--use-network",
            "--default-frame-rate",
            "30",
            "--default-background-color=0xFF0000",
            "--default-script-limits",
            "100",
            "60",
            "--diagnostics-format",
            "json",
        ]),
        [
            "--externs=Foo",
            "--use-network=true",
            "--default-size=800,600",
            "--default-background-color=0xFF0000",
            "--default-script-limits=100,60",
            "--default-frame-rate=30",
            "--swf-version=27",
            "--link-report=r.txt",
            "--diagnostics-format=json",
            "X.as",
        ]
    );
}

/// The seven defaults in flex space form (pairs space-spelled),
/// with `link_report` as the report path.
fn flex_defaults_args(link_report: &str) -> Vec<String> {
    to_owned(&[
        "--use-network=false",
        "--default-size",
        "800",
        "600",
        "--default-background-color=0xFF0000",
        "--default-script-limits",
        "100",
        "60",
        "--default-frame-rate=30",
        "--swf-version=27",
        "--link-report",
        link_report,
    ])
}

/// The same seven in the canonical `=` forms `flex` emits.
fn mxmlc_defaults_args(link_report: &str) -> Vec<String> {
    to_owned(&[
        "--use-network=false",
        "--default-size=800,600",
        "--default-background-color=0xFF0000",
        "--default-script-limits=100,60",
        "--default-frame-rate=30",
        "--swf-version=27",
        &format!("--link-report={link_report}"),
    ])
}

#[test]
fn build_with_defaults_matches_mxmlc_and_link_report_bytes() {
    let dir = scratch("defaults-build");
    let src = write_file(
        &dir,
        "Solo.as",
        "package { public class Solo { public function Solo() {} } }\n",
    );
    let out = dir.join("Solo.swf");
    let report = dir.join("link-report.xml");
    let out_arg = out.display().to_string();
    let report_arg = report.display().to_string();
    let src_arg = src.display().to_string();

    let mut flex_args = flex_base(&dir, "build");
    flex_args.extend(to_owned(&["--output", &out_arg]));
    flex_args.extend(flex_defaults_args(&report_arg));
    flex_args.push(src_arg.clone());
    let (flex_code, flex_out, flex_err) = run_flex(&flex_args);
    assert_eq!(exit_n(flex_code), 0, "flex stderr: {flex_err}");
    let flex_swf = std::fs::read(&out).expect("flex wrote the SWF");
    let flex_report = std::fs::read(&report).expect("flex wrote the link report");
    std::fs::remove_file(&out).expect("remove flex SWF");
    std::fs::remove_file(&report).expect("remove flex report");

    let mut mxmlc_args = mxmlc_base(&dir);
    mxmlc_args.extend(to_owned(&["--output", &out_arg]));
    mxmlc_args.extend(mxmlc_defaults_args(&report_arg));
    mxmlc_args.push(src_arg);
    let (mx_code, mx_out, mx_err) = run_mxmlc(&mxmlc_args);
    assert_eq!(exit_n(mx_code), 0, "mxmlc stderr: {mx_err}");
    let mx_swf = std::fs::read(&out).expect("mxmlc wrote the SWF");
    let mx_report = std::fs::read(&report).expect("mxmlc wrote the link report");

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
    assert_eq!(flex_report, mx_report, "link report byte parity");
}

#[test]
fn check_with_defaults_matches_mxmlc_and_writes_nothing() {
    let dir = scratch("defaults-check");
    let src = write_file(
        &dir,
        "Solo.as",
        "package { public class Solo { public function Solo() {} } }\n",
    );
    let report = dir.join("link-report.xml");
    let report_arg = report.display().to_string();
    let src_arg = src.display().to_string();

    let mut flex_args = flex_base(&dir, "check");
    flex_args.extend(flex_defaults_args(&report_arg));
    flex_args.push(src_arg.clone());
    let (flex_code, flex_out, flex_err) = run_flex(&flex_args);
    assert_eq!(exit_n(flex_code), 0, "flex stderr: {flex_err}");
    assert!(!report.exists(), "flex check wrote a link report");

    let mut mxmlc_args = mxmlc_base(&dir);
    mxmlc_args.extend(mxmlc_defaults_args(&report_arg));
    mxmlc_args.extend(to_owned(&["--check", &src_arg]));
    let (mx_code, mx_out, mx_err) = run_mxmlc(&mxmlc_args);
    assert_eq!(exit_n(mx_code), 0, "mxmlc stderr: {mx_err}");

    assert_eq!(exit_n(flex_code), exit_n(mx_code), "exit parity");
    assert_eq!(flex_out, mx_out, "stdout parity");
    assert_eq!(flex_err, mx_err, "stderr parity");
    assert!(!dir.join("Solo.swf").exists(), "check wrote a SWF");
    assert!(!report.exists(), "mxmlc check wrote a link report");
}

#[test]
fn greedy_pair_space_form_delegates_missing_target() {
    // `--default-size 800 <src>`: the pair eats the would-be
    // target as its height on both surfaces (identical clap
    // shape), so both delegate the pipeline's missing-target
    // diagnostic — flex via the emitted `--default-size=800,<src>`
    // with no positional, `mxmlc` via its space form.
    let dir = scratch("defaults-greedy");
    let src = write_file(
        &dir,
        "Solo.as",
        "package { public class Solo { public function Solo() {} } }\n",
    );
    let src_arg = src.display().to_string();

    let mut flex_args = flex_base(&dir, "build");
    flex_args.push("--diagnostics-format=text".to_string());
    flex_args.extend(to_owned(&["--default-size", "800", &src_arg]));
    let (flex_code, flex_out, flex_err) = run_flex(&flex_args);

    let mut mxmlc_args = mxmlc_base(&dir);
    mxmlc_args.extend(to_owned(&["--default-size", "800", &src_arg]));
    let (mx_code, mx_out, mx_err) = run_mxmlc(&mxmlc_args);

    assert_eq!(exit_n(flex_code), 1, "flex stderr: {flex_err}");
    assert_eq!(exit_n(flex_code), exit_n(mx_code), "exit parity");
    assert_eq!(flex_out, mx_out, "stdout parity");
    assert_eq!(flex_err, mx_err, "stderr parity");
    assert!(
        flex_err.contains("a target file must be specified"),
        "stderr: {flex_err}"
    );
}

#[test]
fn invalid_background_color_delegates_pipeline_error() {
    let dir = scratch("defaults-bad-color");
    let src = write_file(
        &dir,
        "Solo.as",
        "package { public class Solo { public function Solo() {} } }\n",
    );
    let src_arg = src.display().to_string();

    let mut flex_args = flex_base(&dir, "build");
    flex_args.push("--diagnostics-format=text".to_string());
    flex_args.extend(to_owned(&["--default-background-color=red", &src_arg]));
    let (flex_code, flex_out, flex_err) = run_flex(&flex_args);

    let mut mxmlc_args = mxmlc_base(&dir);
    mxmlc_args.extend(to_owned(&["--default-background-color=red", &src_arg]));
    let (mx_code, mx_out, mx_err) = run_mxmlc(&mxmlc_args);

    assert_eq!(exit_n(flex_code), 2, "flex stderr: {flex_err}");
    assert_eq!(exit_n(flex_code), exit_n(mx_code), "exit parity");
    assert_eq!(flex_out, mx_out, "stdout parity");
    assert_eq!(flex_err, mx_err, "stderr parity");
    assert!(
        flex_err.contains("invalid -default-background-color 'red'"),
        "stderr: {flex_err}"
    );
}
