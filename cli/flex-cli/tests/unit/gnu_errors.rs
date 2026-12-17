//! FLEX-160 equivalence matrix (error rows): every surface
//! rejection probed against the pre-migration hand-written
//! `CommonArgs` stays an exit-2 clap error on stderr after the
//! migration (see `gnu_equivalence.rs` for the accept rows).

use super::{exit_n, run_flex_strs};

const ERROR_CASES: &[(&[&str], &str)] = &[
    // Unknown flags, incl. shapes the pipeline accepts but
    // the modern surface never exposed.
    (
        &["build", "--frobnicate", "X.as"],
        "unexpected argument '--frobnicate'",
    ),
    (&["build", "-debug", "X.as"], "unexpected argument '-d'"),
    (&["build", "-z", "X.as"], "unexpected argument '-z'"),
    (
        &["build", "--compiler.library-path=libs", "X.as"],
        "unexpected argument '--compiler.library-path'",
    ),
    (
        &["build", "--compiler.debug=true", "X.as"],
        "unexpected argument '--compiler.debug'",
    ),
    (
        &["build", "--load-config+=cfg.xml", "X.as"],
        "unexpected argument '--load-config+'",
    ),
    // FLEX-2 paths extras: the dotted mxmlc spellings stay
    // unexposed (exit 2), as do Java single-dash and `+=` forms.
    (
        &["build", "--compiler.locale=en_US", "X.as"],
        "unexpected argument '--compiler.locale'",
    ),
    (
        &["build", "--compiler.theme=t.css", "X.as"],
        "unexpected argument '--compiler.theme'",
    ),
    (
        &[
            "build",
            "--compiler.namespaces.namespace=http://e/a,m.xml",
            "X.as",
        ],
        "unexpected argument '--compiler.namespaces.namespace'",
    ),
    (
        &["build", "--compiler.external-library-path=ext", "X.as"],
        "unexpected argument '--compiler.external-library-path'",
    ),
    (
        &["build", "--locale+=en_US", "X.as"],
        "unexpected argument '--locale+'",
    ),
    (
        &["build", "-locale=en_US", "X.as"],
        "unexpected argument '-l'",
    ),
    // FLEX-2 SWC/RSL lists: the dotted compat spelling is the
    // translation target only (never an accepted flex flag);
    // single-dash and `+=` forms stay rejected.
    (
        &["build", "--compiler.include-libraries=a.swc", "X.as"],
        "unexpected argument '--compiler.include-libraries'",
    ),
    (
        &["build", "--externs+=Foo", "X.as"],
        "unexpected argument '--externs+'",
    ),
    (
        &["build", "-externs=Foo", "X.as"],
        "unexpected argument '-e'",
    ),
    // FLEX-2 defaults: single-dash and `+=` spellings stay
    // rejected; duplicates of the single-set scalars reject.
    (
        &["build", "-swf-version=27", "X.as"],
        "unexpected argument '-s'",
    ),
    (
        &["build", "--default-size+=800,600", "X.as"],
        "unexpected argument '--default-size+'",
    ),
    (
        &["build", "--swf-version=27", "--swf-version=28", "X.as"],
        "cannot be used multiple times",
    ),
    (
        &["build", "--use-network=maybe", "X.as"],
        "invalid value 'maybe' for '--use-network[=<bool>]'",
    ),
    // FLEX-2 SWC/RSL remainder: frames.frame stays unexposed
    // (dotted-only), single-dash and `+=` spellings reject,
    // duplicates of the single-set toggles/scalar reject.
    (
        &["build", "--frames.frame=main,Solo", "X.as"],
        "unexpected argument '--frames.frame'",
    ),
    (&["build", "-benchmark", "X.as"], "unexpected argument '-b'"),
    (
        &["build", "--resource-bundle-list+=list.txt", "X.as"],
        "unexpected argument '--resource-bundle-list+'",
    ),
    (
        &["build", "--benchmark", "--benchmark=false", "X.as"],
        "cannot be used multiple times",
    ),
    (
        &[
            "build",
            "--resource-bundle-list=a.txt",
            "--resource-bundle-list=b.txt",
            "X.as",
        ],
        "cannot be used multiple times",
    ),
    (
        &["build", "--benchmark=maybe", "X.as"],
        "invalid value 'maybe' for '--benchmark[=<bool>]'",
    ),
    (
        &["build", "--benchmark=", "X.as"],
        "a value is required for '--benchmark[=<bool>]' but none was supplied",
    ),
    // FLEX-2 compiler flags: dotted spellings stay unexposed,
    // single-dash forms reject, duplicates/bad bools/missing
    // values reject at the flex layer.
    (
        &["build", "--compiler.accessible=false", "X.as"],
        "unexpected argument '--compiler.accessible'",
    ),
    (
        &["build", "--compiler.define=CONFIG::A,1", "X.as"],
        "unexpected argument '--compiler.define'",
    ),
    (
        &[
            "build",
            "--compiler.show-actionscript-warnings=true",
            "X.as",
        ],
        "unexpected argument '--compiler.show-actionscript-warnings'",
    ),
    (
        &["build", "-warnings=false", "X.as"],
        "unexpected argument '-w'",
    ),
    (
        &["build", "--define+=CONFIG::A,1", "X.as"],
        "unexpected argument '--define+'",
    ),
    (
        &["build", "--warnings", "--warnings=false", "X.as"],
        "cannot be used multiple times",
    ),
    (
        &["build", "--jobs=2", "--jobs=3", "X.as"],
        "cannot be used multiple times",
    ),
    (
        &["build", "--warnings=maybe", "X.as"],
        "invalid value 'maybe' for '--warnings[=<bool>]'",
    ),
    (
        &["build", "--accessible=", "X.as"],
        "a value is required for '--accessible[=<bool>]' but none was supplied",
    ),
    (&["build", "--define"], "--define <name,value>"),
    (
        &["build", "--incremental-cache-dir"],
        "--incremental-cache-dir <dir>",
    ),
    (&["build", "--tools-locale"], "--tools-locale <locale>"),
    (&["build", "--projector"], "--projector <file>"),
    (&["build", "--raw-metadata"], "--raw-metadata <xml>"),
    (
        &["build", "--generate-frame-loader=maybe", "X.as"],
        "invalid value 'maybe' for '--generate-frame-loader[=<bool>]'",
    ),
    // check has no --output (any spelling): probed exit 2.
    (
        &["check", "--output", "out.swf", "X.as"],
        "unexpected argument '--output'",
    ),
    (
        &["check", "--output=out.swf", "X.as"],
        "unexpected argument '--output'",
    ),
    (
        &["check", "-o", "out.swf", "X.as"],
        "unexpected argument '-o'",
    ),
    // Duplicates of single-set flags reject.
    (
        &["build", "--flexlib", "a", "--flexlib", "b", "X.as"],
        "cannot be used multiple times",
    ),
    (
        &["build", "--configname", "a", "--configname=b", "X.as"],
        "cannot be used multiple times",
    ),
    (
        &["build", "--project", "a.toml", "--project=b.toml", "X.as"],
        "cannot be used multiple times",
    ),
    (
        &[
            "build",
            "--target-player",
            "27.0",
            "--target-player=28.0",
            "X.as",
        ],
        "cannot be used multiple times",
    ),
    (
        &[
            "build",
            "--diagnostics-format",
            "json",
            "--diagnostics-format=text",
            "X.as",
        ],
        "cannot be used multiple times",
    ),
    (
        &[
            "build",
            "--diagnostics-output",
            "a",
            "--diagnostics-output=b",
            "X.as",
        ],
        "cannot be used multiple times",
    ),
    (
        &["build", "--debug", "--debug=false", "X.as"],
        "cannot be used multiple times",
    ),
    (
        &["build", "-o", "a.swf", "-o", "b.swf", "X.as"],
        "cannot be used multiple times",
    ),
    // Missing values reject.
    (&["build", "--flexlib"], "--flexlib <path>"),
    (&["build", "--configname"], "--configname <name>"),
    (&["build", "--load-config"], "--load-config <filename>"),
    (&["build", "--project"], "--project <filename>"),
    (&["build", "--source-path"], "--source-path <path>"),
    (&["build", "--library-path"], "--library-path <path>"),
    (
        &["build", "--external-library-path"],
        "--external-library-path <path>",
    ),
    (&["build", "--locale"], "--locale <locale>"),
    (&["build", "--theme"], "--theme <filename>"),
    (&["build", "--namespace"], "--namespace <uri,manifest>"),
    (&["build", "--externs"], "--externs <classname>"),
    (&["build", "--includes"], "--includes <classname>"),
    (
        &["build", "--include-libraries"],
        "--include-libraries <library>",
    ),
    (
        &["build", "--include-resource-bundles"],
        "--include-resource-bundles <bundle>",
    ),
    (
        &["build", "--runtime-shared-library-path"],
        "--runtime-shared-library-path <swc,rsl-url>",
    ),
    (
        &["build", "--runtime-shared-libraries"],
        "--runtime-shared-libraries <rsl-url,...>",
    ),
    (&["build", "--rsl-domain"], "--rsl-domain <swc,domain>"),
    (
        &["build", "--resource-bundle-list"],
        "--resource-bundle-list <filename>",
    ),
    (&["build", "--swf-version"], "--swf-version <version>"),
    (&["build", "--link-report"], "--link-report <filename>"),
    (
        &["build", "--default-background-color"],
        "--default-background-color <int>",
    ),
    (
        &["build", "--default-frame-rate"],
        "--default-frame-rate <int>",
    ),
    (
        &["build", "--default-size"],
        "a value is required for '--default-size <width> [height]'",
    ),
    (
        &["build", "--default-script-limits"],
        "a value is required for '--default-script-limits <max-recursion-depth> [max-execution-time]'",
    ),
    (&["build", "--target-player"], "--target-player <version>"),
    (
        &["build", "--diagnostics-format"],
        "--diagnostics-format <format>",
    ),
    (
        &["build", "--diagnostics-output"],
        "--diagnostics-output <filename>",
    ),
    (&["build", "--target"], "--target <source[=output]>"),
    (&["build", "-o"], "--output <filename>"),
    (&["dump-config", "--output"], "--output <filename>"),
    // Bad values: bools and the diagnostics format set.
    (
        &["build", "--debug=maybe", "X.as"],
        "invalid value 'maybe' for '--debug[=<bool>]'",
    ),
    (
        &["build", "--debug=", "X.as"],
        "a value is required for '--debug[=<bool>]' but none was supplied",
    ),
    (
        &["build", "--optimize=maybe", "X.as"],
        "invalid value 'maybe' for '--optimize[=<bool>]'",
    ),
    (
        &["build", "--strict=maybe", "X.as"],
        "invalid value 'maybe' for '--strict[=<bool>]'",
    ),
    (
        &["build", "--diagnostics-format=yaml", "X.as"],
        "invalid value 'yaml' for '--diagnostics-format <format>'",
    ),
    (
        &["build", "--diagnostics-format=", "X.as"],
        "a value is required for '--diagnostics-format <format>' but none was supplied",
    ),
    // dump-config requires its -o (probed required-args error).
    (
        &["dump-config", "--flexlib", "/fw", "Main.as"],
        "the following required arguments were not provided",
    ),
];

#[test]
fn surface_errors_stay_exit2_clap_errors() {
    for (args, needle) in ERROR_CASES {
        let (code, out, err) = run_flex_strs(args);
        assert_eq!(exit_n(code), 2, "argv {args:?} stdout: {out} stderr: {err}");
        assert!(out.is_empty(), "argv {args:?} stdout: {out}");
        assert!(
            err.contains(needle),
            "argv {args:?} stderr missing {needle:?}: {err}"
        );
    }
}
