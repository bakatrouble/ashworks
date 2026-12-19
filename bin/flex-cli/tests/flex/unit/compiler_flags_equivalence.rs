//! FLEX-2 compiler-flags equivalence: the remaining `Compiler`
//! group spellings (`--accessible`, `--as3`, `--es`, `--warnings`,
//! `--keep-generated-actionscript`, `--show-*-warnings`,
//! `--omit-trace-statements`, `--allow-source-path-overlap`,
//! `--define`, `--jobs`/`-j`, `--incremental-cache-dir`) on `flex
//! build`/`check`/`dump-config` translate to the pipeline's
//! canonical forms and delegate identically (modulo the SWF
//! byte-count mask) to the equivalent direct `mxmlc` invocation.
//! Surface rejections live in `gnu_errors.rs`.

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
fn translate_compiler_flag_rows_match_mxmlc_canonical() {
    let cases: Vec<(&[&str], &[&str])> = vec![
        // Tri-state bools: bare reads true, value needs `=`, the
        // space form never consumes the next token.
        (&["build", "--accessible"], &["--accessible=true"]),
        (&["build", "--accessible=false"], &["--accessible=false"]),
        (
            &["build", "--accessible", "false", "X.as"],
            &["--accessible=true", "false", "X.as"],
        ),
        (&["build", "--as3"], &["--as3=true"]),
        (&["build", "--es=false"], &["--es=false"]),
        (&["build", "--warnings"], &["--warnings=true"]),
        (
            &["build", "--keep-generated-actionscript"],
            &["--keep-generated-actionscript=true"],
        ),
        (
            &["build", "--show-actionscript-warnings=false"],
            &["--show-actionscript-warnings=false"],
        ),
        (
            &["build", "--show-binding-warnings"],
            &["--show-binding-warnings=true"],
        ),
        (
            &["build", "--show-deprecation-warnings=true"],
            &["--show-deprecation-warnings=true"],
        ),
        (
            &["build", "--omit-trace-statements=false"],
            &["--omit-trace-statements=false"],
        ),
        // Dotted-only in the pipeline: the leaf spelling
        // translates to the canonical dotted form.
        (
            &["build", "--allow-source-path-overlap"],
            &["--compiler.allow-source-path-overlap=true"],
        ),
        // Repeatable defines translate one token per use, in
        // argv order, to the pipeline's canonical flag.
        (
            &["build", "--define=CONFIG::A,1", "--define", "CONFIG::B,2"],
            &[
                "--compiler.define=CONFIG::A,1",
                "--compiler.define=CONFIG::B,2",
            ],
        ),
        // Jobs: bare long and bare short both read `auto`;
        // explicit values need `=` (the pipeline's shape).
        (&["build", "--jobs"], &["--jobs=auto"]),
        (&["build", "-j"], &["--jobs=auto"]),
        (&["build", "--jobs=2"], &["--jobs=2"]),
        (&["build", "-j=2"], &["--jobs=2"]),
        (
            &["build", "--jobs", "2", "X.as"],
            &["--jobs=auto", "2", "X.as"],
        ),
        (
            &[
                "build",
                "--keep-as3-metadata",
                "Salt",
                "--keep-as3-metadata=Pepper",
            ],
            &[
                "--compiler.keep-as3-metadata=Salt",
                "--compiler.keep-as3-metadata=Pepper",
            ],
        ),
        (
            &["build", "--incremental-cache-dir", "cache"],
            &["--incremental-cache-dir=cache"],
        ),
        (
            &["build", "--incremental-cache-dir="],
            &["--incremental-cache-dir="],
        ),
        (&["build", "--define="], &["--compiler.define="]),
        // Prefix-less Java extras from mxmlc's DottedExtras group.
        (
            &["build", "--generate-frame-loader=false"],
            &["--generate-frame-loader=false"],
        ),
        (
            &["build", "--tools-locale", "en_US"],
            &["--tools-locale=en_US"],
        ),
        (&["build", "--projector=app.exe"], &["--projector=app.exe"]),
        (&["build", "--raw-metadata=<x/>"], &["--raw-metadata=<x/>"]),
    ];
    // Empty bool values reject at the flex layer (bool parser).
    assert!(flex_cli::flex::translate(&to_owned(&["build", "--warnings="])).is_err());
    for (args, expected) in cases {
        assert_eq!(translate_ok(args).as_slice(), expected, "argv {args:?}");
    }
}

#[test]
fn translate_compiler_flags_canonical_order_after_toggles() {
    assert_eq!(
        translate_ok(&[
            "build",
            "X.as",
            "--source-path",
            "src",
            "--jobs=2",
            "--strict",
            "--define=CONFIG::A,1",
            "--accessible=false",
            "--incremental-cache-dir=cache",
            "--omit-trace-statements",
        ]),
        [
            "--strict=true",
            "--accessible=false",
            "--omit-trace-statements=true",
            "--compiler.define=CONFIG::A,1",
            "--jobs=2",
            "--incremental-cache-dir=cache",
            "--source-path=src",
            "X.as",
        ]
    );
}

#[test]
fn build_with_compiler_flags_matches_mxmlc() {
    let dir = scratch("compiler-flags-build");
    let src = write_file(
        &dir,
        "Solo.as",
        "package { public class Solo { public function Solo() { trace(1); } } }\n",
    );
    let src_arg = src.to_string_lossy().into_owned();
    let out = dir.join("out.swf");
    let out_arg = out.to_string_lossy().into_owned();

    let mut flex_args = flex_base(&dir, "build");
    flex_args.extend(to_owned(&[
        "--accessible=false",
        "--warnings=false",
        "--keep-generated-actionscript=true",
        "--show-actionscript-warnings=false",
        "--show-binding-warnings=false",
        "--show-deprecation-warnings=false",
        "--omit-trace-statements=false",
        "--allow-source-path-overlap=true",
        "--define=CONFIG::ANSWER,42",
        "--jobs=2",
        &format!("--output={out_arg}"),
        &src_arg,
    ]));
    let (flex_code, flex_out, flex_err) = run_flex(&flex_args);
    assert_eq!(exit_n(flex_code), 0, "flex stderr: {flex_err}");
    let flex_swf = std::fs::read(&out).expect("flex wrote out.swf");
    std::fs::remove_file(&out).expect("remove flex out.swf");

    let mut mxmlc_args = mxmlc_base(&dir);
    mxmlc_args.extend(to_owned(&[
        "--accessible=false",
        "--warnings=false",
        "--keep-generated-actionscript=true",
        "--show-actionscript-warnings=false",
        "--show-binding-warnings=false",
        "--show-deprecation-warnings=false",
        "--omit-trace-statements=false",
        "--compiler.allow-source-path-overlap=true",
        "--compiler.define=CONFIG::ANSWER,42",
        "--jobs=2",
        &format!("--output={out_arg}"),
        &src_arg,
    ]));
    let (mx_code, mx_out, mx_err) = run_mxmlc(&mxmlc_args);
    assert_eq!(exit_n(mx_code), 0, "mxmlc stderr: {mx_err}");

    assert_eq!(flex_err, mx_err, "stderr parity");
    assert_eq!(
        stdout_modulo_byte_counts(&flex_out),
        stdout_modulo_byte_counts(&mx_out),
        "stdout parity modulo byte count"
    );
    let mx_swf = std::fs::read(&out).expect("mxmlc wrote out.swf");
    assert_eq!(
        masked_tag_dump(&flex_swf),
        masked_tag_dump(&mx_swf),
        "masked SWF parity"
    );
}

#[test]
fn check_with_jobs_and_incremental_cache_matches_mxmlc() {
    let dir = scratch("compiler-flags-check");
    let src = write_file(
        &dir,
        "Solo.as",
        "package { public class Solo { public function Solo() {} } }\n",
    );
    let src_arg = src.to_string_lossy().into_owned();
    let cache = dir.join("cache");
    let cache_arg = cache.to_string_lossy().into_owned();

    let mut flex_args = flex_base(&dir, "check");
    flex_args.extend(to_owned(&[
        "-j",
        &format!("--incremental-cache-dir={cache_arg}"),
        &src_arg,
    ]));
    let (flex_code, flex_out, flex_err) = run_flex(&flex_args);
    assert_eq!(exit_n(flex_code), 0, "flex stderr: {flex_err}");

    let mut mxmlc_args = mxmlc_base(&dir);
    mxmlc_args.extend(to_owned(&[
        "-j",
        &format!("--incremental-cache-dir={cache_arg}"),
        "--check",
        &src_arg,
    ]));
    let (mx_code, mx_out, mx_err) = run_mxmlc(&mxmlc_args);
    assert_eq!(exit_n(mx_code), 0, "mxmlc stderr: {mx_err}");
    assert_eq!(flex_out, mx_out, "stdout parity");
    assert_eq!(flex_err, mx_err, "stderr parity");
    assert!(!dir.join("Solo.swf").exists(), "check wrote a SWF");
}

#[test]
fn build_with_extras_matches_mxmlc() {
    let dir = scratch("compiler-flags-extras");
    let src = write_file(
        &dir,
        "Solo.as",
        "package { public class Solo { public function Solo() {} } }\n",
    );
    let src_arg = src.to_string_lossy().into_owned();
    let out = dir.join("out.swf");
    let out_arg = out.to_string_lossy().into_owned();
    // A missing projector stub is the pipeline's plain-SWF
    // fallback on both sides (the prepend itself is mxmlc's own
    // surface and not parseable by the masked tag dump).
    let stub_arg = dir.join("no-such-stub.exe").to_string_lossy().into_owned();

    let mut flex_args = flex_base(&dir, "build");
    flex_args.extend(to_owned(&[
        "--generate-frame-loader=false",
        "--tools-locale=en_US",
        &format!("--projector={stub_arg}"),
        "--raw-metadata=<movie/>",
        &format!("--output={out_arg}"),
        &src_arg,
    ]));
    let (flex_code, flex_out, flex_err) = run_flex(&flex_args);
    assert_eq!(exit_n(flex_code), 0, "flex stderr: {flex_err}");
    let flex_swf = std::fs::read(&out).expect("flex wrote out.swf");
    std::fs::remove_file(&out).expect("remove flex out.swf");

    let mut mxmlc_args = mxmlc_base(&dir);
    mxmlc_args.extend(to_owned(&[
        "--generate-frame-loader=false",
        "--tools-locale=en_US",
        &format!("--projector={stub_arg}"),
        "--raw-metadata=<movie/>",
        &format!("--output={out_arg}"),
        &src_arg,
    ]));
    let (mx_code, mx_out, mx_err) = run_mxmlc(&mxmlc_args);
    assert_eq!(exit_n(mx_code), 0, "mxmlc stderr: {mx_err}");
    assert_eq!(flex_err, mx_err, "stderr parity");
    assert_eq!(
        stdout_modulo_byte_counts(&flex_out),
        stdout_modulo_byte_counts(&mx_out),
        "stdout parity modulo byte count"
    );
    let mx_swf = std::fs::read(&out).expect("mxmlc wrote out.swf");
    assert_eq!(
        masked_tag_dump(&flex_swf),
        masked_tag_dump(&mx_swf),
        "masked SWF parity"
    );
}

#[test]
fn invalid_tools_locale_delegates_pipeline_diagnostic() {
    let dir = scratch("compiler-flags-tools-locale-err");
    let src = write_file(
        &dir,
        "Solo.as",
        "package { public class Solo { public function Solo() {} } }\n",
    );
    let src_arg = src.to_string_lossy().into_owned();

    let mut flex_args = flex_base(&dir, "build");
    flex_args.push("--diagnostics-format=text".to_string());
    flex_args.extend(to_owned(&["--tools-locale=xx_YY", &src_arg]));
    let (flex_code, flex_out, flex_err) = run_flex(&flex_args);

    let mut mxmlc_args = mxmlc_base(&dir);
    mxmlc_args.extend(to_owned(&["--tools-locale=xx_YY", &src_arg]));
    let (mx_code, mx_out, mx_err) = run_mxmlc(&mxmlc_args);

    assert_eq!(exit_n(flex_code), exit_n(mx_code), "exit parity");
    assert_ne!(
        exit_n(mx_code),
        0,
        "pipeline must reject --tools-locale=xx_YY"
    );
    assert_eq!(flex_out, mx_out, "stdout parity");
    assert_eq!(flex_err, mx_err, "stderr parity");
}

#[test]
fn invalid_jobs_value_delegates_pipeline_diagnostic() {
    let dir = scratch("compiler-flags-jobs-err");
    let src = write_file(
        &dir,
        "Solo.as",
        "package { public class Solo { public function Solo() {} } }\n",
    );
    let src_arg = src.to_string_lossy().into_owned();

    let mut flex_args = flex_base(&dir, "build");
    flex_args.push("--diagnostics-format=text".to_string());
    flex_args.extend(to_owned(&["--jobs=abc", &src_arg]));
    let (flex_code, flex_out, flex_err) = run_flex(&flex_args);

    let mut mxmlc_args = mxmlc_base(&dir);
    mxmlc_args.extend(to_owned(&["--jobs=abc", &src_arg]));
    let (mx_code, mx_out, mx_err) = run_mxmlc(&mxmlc_args);

    assert_eq!(exit_n(flex_code), exit_n(mx_code), "exit parity");
    assert_ne!(exit_n(mx_code), 0, "pipeline must reject --jobs=abc");
    assert_eq!(flex_out, mx_out, "stdout parity");
    assert_eq!(flex_err, mx_err, "stderr parity");
}
