//! FLEX-2 SWC/RSL equivalence: `--externs`, `--includes`,
//! `--include-libraries`, `--include-resource-bundles`,
//! `--runtime-shared-library-path(s)` and `--rsl-domain` on
//! `flex build`/`check` delegate byte-identically (modulo the
//! SWF byte-count mask) to the equivalent direct `mxmlc`
//! invocation on the same hermetic fixture. Empty-`=` rows
//! live in `gnu_equivalence.rs`; surface rejections in
//! `gnu_errors.rs`.

use super::{
    exit_n, flex_base, masked_tag_dump, mxmlc_base, run_flex, run_mxmlc, scratch,
    stdout_modulo_byte_counts, write_file,
};

fn to_owned(args: &[&str]) -> Vec<String> {
    args.iter().map(std::string::ToString::to_string).collect()
}

#[test]
fn translate_swc_list_rows_match_mxmlc_canonical() {
    // include-libraries maps to the pipeline's dotted compat
    // spelling; the rest forward prefix-less, comma values
    // verbatim. Space and `=` forms and repeats all collapse
    // to one `--flag=value` per use.
    let cases: Vec<(&[&str], &[&str])> = vec![
        (
            &["build", "--externs", "Foo", "--externs=Bar,Baz"],
            &["--externs=Foo", "--externs=Bar,Baz"],
        ),
        (
            &["build", "--includes", "Foo", "--includes=Bar,Baz"],
            &["--includes=Foo", "--includes=Bar,Baz"],
        ),
        (
            &[
                "build",
                "--include-libraries",
                "a.swc",
                "--include-libraries=b.swc",
            ],
            &[
                "--compiler.include-libraries=a.swc",
                "--compiler.include-libraries=b.swc",
            ],
        ),
        (
            &[
                "build",
                "--include-resource-bundles",
                "b1",
                "--include-resource-bundles=b2",
            ],
            &[
                "--include-resource-bundles=b1",
                "--include-resource-bundles=b2",
            ],
        ),
        (
            &[
                "build",
                "--runtime-shared-library-path",
                "a.swc,http://e/a.swf",
                "--runtime-shared-library-path=b.swc,http://e/b.swf,http://e/f.swf",
            ],
            &[
                "--runtime-shared-library-path=a.swc,http://e/a.swf",
                "--runtime-shared-library-path=b.swc,http://e/b.swf,http://e/f.swf",
            ],
        ),
        (
            &[
                "build",
                "--runtime-shared-libraries",
                "http://e/a.swf",
                "--runtime-shared-libraries=http://e/b.swf,http://e/c.swf",
            ],
            &[
                "--runtime-shared-libraries=http://e/a.swf",
                "--runtime-shared-libraries=http://e/b.swf,http://e/c.swf",
            ],
        ),
        (
            &[
                "build",
                "--rsl-domain",
                "a.swc,current",
                "--rsl-domain=b.swc,parent",
            ],
            &["--rsl-domain=a.swc,current", "--rsl-domain=b.swc,parent"],
        ),
    ];
    for (args, expected) in cases {
        let argv = flex_cli::flex::translate(&to_owned(args)).expect("translate flex argv");
        assert_eq!(argv.as_slice(), expected, "argv {args:?}");
    }
}

/// The six SWC/RSL list flags in flex space form.
fn flex_swc_args() -> Vec<String> {
    to_owned(&[
        "--externs",
        "Foo,Bar",
        "--includes",
        "Foo",
        "--include-resource-bundles",
        "b1",
        "--runtime-shared-library-path",
        "a.swc,http://example.com/a.swf",
        "--runtime-shared-libraries",
        "http://example.com/b.swf",
        "--rsl-domain",
        "a.swc,current",
    ])
}

/// The same six flags in the canonical `=` forms `flex` emits
/// (the order `flex` emits them in).
fn mxmlc_swc_args() -> Vec<String> {
    to_owned(&[
        "--externs=Foo,Bar",
        "--includes=Foo",
        "--include-resource-bundles=b1",
        "--runtime-shared-library-path=a.swc,http://example.com/a.swf",
        "--runtime-shared-libraries=http://example.com/b.swf",
        "--rsl-domain=a.swc,current",
    ])
}

#[test]
fn build_with_swc_lists_matches_mxmlc() {
    let dir = scratch("swc-build");
    let src = write_file(
        &dir,
        "Solo.as",
        "package { public class Solo { public function Solo() {} } }\n",
    );
    let out = dir.join("Solo.swf");
    let out_arg = out.display().to_string();
    let src_arg = src.display().to_string();

    let mut flex_args = flex_base(&dir, "build");
    flex_args.push("--diagnostics-format=text".to_string());
    flex_args.extend(to_owned(&["--output", &out_arg]));
    flex_args.extend(flex_swc_args());
    flex_args.push(src_arg.clone());
    let (flex_code, flex_out, flex_err) = run_flex(&flex_args);
    assert_eq!(exit_n(flex_code), 0, "flex stderr: {flex_err}");
    let flex_swf = std::fs::read(&out).expect("flex wrote the SWF");
    std::fs::remove_file(&out).expect("remove flex SWF");

    let mut mxmlc_args = mxmlc_base(&dir);
    mxmlc_args.extend(to_owned(&["--output", &out_arg]));
    mxmlc_args.extend(mxmlc_swc_args());
    mxmlc_args.push(src_arg);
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
fn check_with_swc_lists_matches_mxmlc() {
    let dir = scratch("swc-check");
    let src = write_file(
        &dir,
        "Solo.as",
        "package { public class Solo { public function Solo() {} } }\n",
    );
    let src_arg = src.display().to_string();

    let mut flex_args = flex_base(&dir, "check");
    flex_args.push("--diagnostics-format=text".to_string());
    flex_args.extend(flex_swc_args());
    flex_args.push(src_arg.clone());
    let (flex_code, flex_out, flex_err) = run_flex(&flex_args);
    assert_eq!(exit_n(flex_code), 0, "flex stderr: {flex_err}");

    let mut mxmlc_args = mxmlc_base(&dir);
    mxmlc_args.extend(mxmlc_swc_args());
    mxmlc_args.extend(to_owned(&["--check", &src_arg]));
    let (mx_code, mx_out, mx_err) = run_mxmlc(&mxmlc_args);
    assert_eq!(exit_n(mx_code), 0, "mxmlc stderr: {mx_err}");

    assert_eq!(exit_n(flex_code), exit_n(mx_code), "exit parity");
    assert_eq!(flex_out, mx_out, "stdout parity");
    assert_eq!(flex_err, mx_err, "stderr parity");
    assert!(!dir.join("Solo.swf").exists(), "check wrote a SWF");
}

#[test]
fn missing_include_library_delegates_pipeline_error() {
    // A force-load SWC that cannot be opened is the pipeline's
    // own exit-1 diagnostic on both surfaces. (No valid-build
    // row: the hermetic fixture has no real .swc to force-load;
    // the translate rows pin the dotted canonical form.)
    let dir = scratch("swc-missing-lib");
    let src = write_file(
        &dir,
        "Solo.as",
        "package { public class Solo { public function Solo() {} } }\n",
    );
    let missing = dir.join("nope.swc").display().to_string();
    let src_arg = src.display().to_string();

    let mut flex_args = flex_base(&dir, "build");
    flex_args.push("--diagnostics-format=text".to_string());
    flex_args.extend(to_owned(&["--include-libraries", &missing, &src_arg]));
    let (flex_code, flex_out, flex_err) = run_flex(&flex_args);

    let mut mxmlc_args = mxmlc_base(&dir);
    mxmlc_args.extend(to_owned(&[
        &format!("--compiler.include-libraries={missing}"),
        &src_arg,
    ]));
    let (mx_code, mx_out, mx_err) = run_mxmlc(&mxmlc_args);

    assert_eq!(exit_n(flex_code), 1, "flex stderr: {flex_err}");
    assert_eq!(exit_n(flex_code), exit_n(mx_code), "exit parity");
    assert_eq!(flex_out, mx_out, "stdout parity");
    assert_eq!(flex_err, mx_err, "stderr parity");
    assert!(flex_err.contains("unable to open"), "stderr: {flex_err}");
    assert!(flex_err.contains("nope.swc"), "stderr: {flex_err}");
    assert!(!dir.join("Solo.swf").exists(), "error build wrote a SWF");
}

#[test]
fn invalid_rsl_domain_delegates_pipeline_validation() {
    // The domain half of `swc,domain` is pipeline-validated
    // (`current|default|parent|top-level`); flex forwards the
    // value verbatim and inherits the exit-1 diagnostic.
    let dir = scratch("swc-bad-domain");
    let src = write_file(
        &dir,
        "Solo.as",
        "package { public class Solo { public function Solo() {} } }\n",
    );
    let src_arg = src.display().to_string();

    let mut flex_args = flex_base(&dir, "build");
    flex_args.push("--diagnostics-format=text".to_string());
    flex_args.extend(to_owned(&["--rsl-domain", "a.swc,bogus", &src_arg]));
    let (flex_code, flex_out, flex_err) = run_flex(&flex_args);

    let mut mxmlc_args = mxmlc_base(&dir);
    mxmlc_args.extend(to_owned(&["--rsl-domain=a.swc,bogus", &src_arg]));
    let (mx_code, mx_out, mx_err) = run_mxmlc(&mxmlc_args);

    assert_eq!(exit_n(flex_code), 1, "flex stderr: {flex_err}");
    assert_eq!(exit_n(flex_code), exit_n(mx_code), "exit parity");
    assert_eq!(flex_out, mx_out, "stdout parity");
    assert_eq!(flex_err, mx_err, "stderr parity");
    assert!(
        flex_err.contains("must be one of the following"),
        "stderr: {flex_err}"
    );
    assert!(!dir.join("Solo.swf").exists(), "error build wrote a SWF");
}
