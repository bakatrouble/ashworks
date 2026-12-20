//! `flex check` equivalence (maps to `mxmlc --check`) and
//! `--diagnostics-format` passthrough (json/sarif rendered by the
//! shared pipeline).

use super::{exit_n, flex_base, mxmlc_base, run_flex, run_mxmlc, scratch, write_file};

fn to_owned(args: &[&str]) -> Vec<String> {
    args.iter().map(std::string::ToString::to_string).collect()
}

#[test]
fn check_valid_matches_mxmlc_check_and_writes_nothing() {
    let dir = scratch("check-valid");
    let src = write_file(
        &dir,
        "Solo.as",
        "package { public class Solo { public function Solo() {} } }\n",
    );
    let src_arg = src.to_string_lossy().into_owned();

    let mut flex_args = flex_base(&dir, "check");
    flex_args.push(src_arg.clone());
    let (flex_code, flex_out, flex_err) = run_flex(&flex_args);

    let mut mxmlc_args = mxmlc_base(&dir);
    mxmlc_args.extend(to_owned(&["--check", &src_arg]));
    let (mx_code, mx_out, mx_err) = run_mxmlc(&mxmlc_args);

    assert_eq!(exit_n(flex_code), 0, "flex stderr: {flex_err}");
    assert_eq!(exit_n(mx_code), 0, "mxmlc stderr: {mx_err}");
    assert_eq!(
        flex_out, mx_out,
        "stdout parity (no progress line in check)"
    );
    assert_eq!(flex_err, mx_err, "stderr parity");
    assert!(!dir.join("Solo.swf").exists(), "check wrote a SWF");
}

#[test]
fn check_error_matches_mxmlc_check() {
    let dir = scratch("check-error");
    let src = write_file(
        &dir,
        "T.as",
        "package {\nimport a.B;\nimport c.D;\npublic class T {}\n}\n",
    );
    let src_arg = src.to_string_lossy().into_owned();

    let mut flex_args = flex_base(&dir, "check");
    flex_args.push("--diagnostics-format=text".to_string());
    flex_args.push(src_arg.clone());
    let (flex_code, flex_out, flex_err) = run_flex(&flex_args);

    let mut mxmlc_args = mxmlc_base(&dir);
    mxmlc_args.extend(to_owned(&["--check", &src_arg]));
    let (mx_code, mx_out, mx_err) = run_mxmlc(&mxmlc_args);

    assert_eq!(exit_n(flex_code), 2, "flex stderr: {flex_err}");
    assert_eq!(exit_n(mx_code), 2, "mxmlc stderr: {mx_err}");
    assert_eq!(flex_out, mx_out, "stdout parity");
    assert_eq!(flex_err, mx_err, "stderr parity");
    assert!(!dir.join("T.swf").exists(), "check wrote a SWF");
}

#[test]
fn check_multi_target_matches_mxmlc_check_and_writes_nothing() {
    let dir = scratch("check-multi");
    let good = write_file(
        &dir,
        "Good.as",
        "package { public class Good { public function Good() {} } }\n",
    );
    let missing = dir.join("Missing.as");
    let spec_good = format!("{}={}", good.display(), dir.join("Good.swf").display());
    let spec_missing = format!(
        "{}={}",
        missing.display(),
        dir.join("Missing.swf").display()
    );

    let mut flex_args = flex_base(&dir, "check");
    flex_args.push("--diagnostics-format=text".to_string());
    flex_args.extend(to_owned(&[
        &format!("--target={spec_good}"),
        &format!("--target={spec_missing}"),
    ]));
    let (flex_code, flex_out, flex_err) = run_flex(&flex_args);

    let mut mxmlc_args = mxmlc_base(&dir);
    mxmlc_args.extend(to_owned(&[
        "--check",
        &format!("--target={spec_good}"),
        &format!("--target={spec_missing}"),
    ]));
    let (mx_code, mx_out, mx_err) = run_mxmlc(&mxmlc_args);

    assert_eq!(exit_n(flex_code), 1, "flex stderr: {flex_err}");
    assert_eq!(exit_n(mx_code), 1, "mxmlc stderr: {mx_err}");
    assert_eq!(flex_out, mx_out, "stdout parity");
    assert_eq!(flex_err, mx_err, "stderr parity");
    assert!(!dir.join("Good.swf").exists(), "check wrote Good.swf");
    assert!(!dir.join("Missing.swf").exists(), "check wrote Missing.swf");
}

#[test]
fn diagnostics_json_check_and_sarif_build_match_mxmlc() {
    let dir = scratch("diag");
    let src = write_file(
        &dir,
        "T.as",
        "package {\nimport a.B;\nimport c.D;\npublic class T {}\n}\n",
    );
    let src_arg = src.to_string_lossy().into_owned();

    // JSON via `flex check` vs `mxmlc --check`, same output path.
    let diag = dir.join("diag.json");
    let diag_arg = diag.to_string_lossy().into_owned();
    let mut flex_args = flex_base(&dir, "check");
    flex_args.extend(to_owned(&[
        "--diagnostics-format=json",
        &format!("--diagnostics-output={diag_arg}"),
        &src_arg,
    ]));
    let (flex_code, _, flex_err) = run_flex(&flex_args);
    assert_eq!(exit_n(flex_code), 2, "flex stderr: {flex_err}");
    assert!(
        !flex_err.contains("Error:"),
        "structured stderr: {flex_err}"
    );
    let flex_doc = std::fs::read_to_string(&diag).expect("flex wrote diag.json");
    std::fs::remove_file(&diag).expect("remove flex diag.json");

    let mut mxmlc_args = mxmlc_base(&dir);
    mxmlc_args.extend(to_owned(&[
        "--diagnostics-format=json",
        &format!("--diagnostics-output={diag_arg}"),
        "--check",
        &src_arg,
    ]));
    let (mx_code, _, mx_err) = run_mxmlc(&mxmlc_args);
    assert_eq!(exit_n(mx_code), 2, "mxmlc stderr: {mx_err}");
    let mx_doc = std::fs::read_to_string(&diag).expect("mxmlc wrote diag.json");
    assert_eq!(flex_doc, mx_doc, "JSON document parity");
    assert!(
        flex_doc.contains("\"schema\": \"flex-diagnostics/1\""),
        "{flex_doc}"
    );
    assert_eq!(
        flex_doc.matches("\"severity\": \"error\"").count(),
        2,
        "{flex_doc}"
    );
    // The document is rendered by the shared pipeline, so it names
    // the pipeline tool, not the flex front end (pinned, by design).
    assert!(flex_doc.contains("\"name\": \"mxmlc\""), "{flex_doc}");

    // SARIF via `flex build` vs plain `mxmlc`, same output path.
    let sarif = dir.join("diag.sarif");
    let sarif_arg = sarif.to_string_lossy().into_owned();
    let mut flex_args = flex_base(&dir, "build");
    flex_args.extend(to_owned(&[
        "--diagnostics-format=sarif",
        &format!("--diagnostics-output={sarif_arg}"),
        &src_arg,
    ]));
    let (flex_code, _, flex_err) = run_flex(&flex_args);
    assert_eq!(exit_n(flex_code), 2, "flex stderr: {flex_err}");
    let flex_doc = std::fs::read_to_string(&sarif).expect("flex wrote diag.sarif");
    std::fs::remove_file(&sarif).expect("remove flex diag.sarif");

    let mut mxmlc_args = mxmlc_base(&dir);
    mxmlc_args.extend(to_owned(&[
        "--diagnostics-format=sarif",
        &format!("--diagnostics-output={sarif_arg}"),
        &src_arg,
    ]));
    let (mx_code, _, mx_err) = run_mxmlc(&mxmlc_args);
    assert_eq!(exit_n(mx_code), 2, "mxmlc stderr: {mx_err}");
    let mx_doc = std::fs::read_to_string(&sarif).expect("mxmlc wrote diag.sarif");
    assert_eq!(flex_doc, mx_doc, "SARIF document parity");
    assert!(flex_doc.contains("\"version\": \"2.1.0\""), "{flex_doc}");
    assert_eq!(
        flex_doc.matches("\"level\": \"error\"").count(),
        2,
        "{flex_doc}"
    );
}
