//! Translation table (pure) and `flex`-surface help/error sanity.
//! These inputs never reach the pipeline: help/version exit 0 on
//! stdout, surface errors exit 2 on stderr (clap convention).

use super::{exit_n, run_flex_strs};

fn translate_strs(args: &[&str]) -> Vec<String> {
    let owned: Vec<String> = args.iter().map(std::string::ToString::to_string).collect();
    ashworks::flex::translate(&owned).expect("translate flex argv")
}

#[test]
fn translate_build_full_flag_table() {
    let argv = translate_strs(&[
        "build",
        "--flexlib",
        "/fw",
        "--configname",
        "flex",
        "--load-config",
        "cfg.xml",
        "--load-config=cfg2.xml",
        "--project",
        "flex.toml",
        "--output",
        "out.swf",
        "--target-player",
        "27.0",
        "--debug",
        "--optimize=false",
        "--strict=true",
        "--source-path",
        "src",
        "--source-path=src2,src3",
        "--library-path",
        "libs",
        "--library-path=libs2",
        "--external-library-path",
        "externs",
        "--external-library-path=externs2",
        "--locale",
        "en_US",
        "--locale=en_US,en_GB",
        "--theme",
        "theme.css",
        "--namespace",
        "http://e/a,manifest.xml",
        "--externs",
        "Foo,Bar",
        "--includes=Foo",
        "--include-libraries",
        "a.swc",
        "--include-resource-bundles=b1",
        "--runtime-shared-library-path",
        "a.swc,http://e/a.swf",
        "--runtime-shared-libraries=http://e/b.swf",
        "--rsl-domain",
        "a.swc,current",
        "--static-link-runtime-shared-libraries=false",
        "--include-inheritance-dependencies-only",
        "--benchmark=true",
        "--resource-bundle-list",
        "bundles.txt",
        "--diagnostics-format",
        "json",
        "--diagnostics-output",
        "d.json",
        "--target",
        "a=A.swf",
        "--target=b=B.swf",
    ]);
    assert_eq!(
        argv,
        [
            "--load-config=cfg.xml",
            "--load-config=cfg2.xml",
            "--project=flex.toml",
            "--flexlib=/fw",
            "--configname=flex",
            "--output=out.swf",
            "--target-player=27.0",
            "--debug=true",
            "--optimize=false",
            "--strict=true",
            "--source-path=src",
            "--source-path=src2,src3",
            "--compiler.library-path=libs",
            "--compiler.library-path=libs2",
            "--compiler.external-library-path=externs",
            "--compiler.external-library-path=externs2",
            "--locale=en_US",
            "--locale=en_US,en_GB",
            "--theme=theme.css",
            "--namespace=http://e/a,manifest.xml",
            "--externs=Foo,Bar",
            "--includes=Foo",
            "--compiler.include-libraries=a.swc",
            "--include-resource-bundles=b1",
            "--runtime-shared-library-path=a.swc,http://e/a.swf",
            "--runtime-shared-libraries=http://e/b.swf",
            "--rsl-domain=a.swc,current",
            "--static-link-runtime-shared-libraries=false",
            "--include-inheritance-dependencies-only=true",
            "--benchmark=true",
            "--resource-bundle-list=bundles.txt",
            "--diagnostics-format=json",
            "--diagnostics-output=d.json",
            "--target=a=A.swf",
            "--target=b=B.swf",
        ]
    );
}

#[test]
fn translate_check_adds_check_flag_and_no_output() {
    let argv = translate_strs(&[
        "check",
        "--flexlib",
        "/fw",
        "--debug=false",
        "--diagnostics-format",
        "sarif",
        "Main.as",
    ]);
    assert_eq!(
        argv,
        [
            "--flexlib=/fw",
            "--debug=false",
            "--diagnostics-format=sarif",
            "--check",
            "Main.as",
        ]
    );
}

#[test]
fn translate_shields_dash_leading_target_behind_dashdash() {
    let argv = translate_strs(&["build", "--", "-Odd.as"]);
    assert_eq!(argv, ["--", "-Odd.as"]);
}

#[test]
fn top_level_help_version_and_bare_invocation() {
    let (code, out, err) = run_flex_strs(&["--help"]);
    assert_eq!(exit_n(code), 0, "stderr: {err}");
    assert!(err.is_empty(), "stderr: {err}");
    assert!(out.contains("Usage: ashworks"), "stdout: {out}");
    assert!(out.contains("build"), "stdout: {out}");
    assert!(out.contains("check"), "stdout: {out}");
    assert!(out.contains("dump-config"), "stdout: {out}");
    assert!(out.contains("library"), "stdout: {out}");
    assert!(out.contains("completions"), "stdout: {out}");

    let (code, out, err) = run_flex_strs(&["--version"]);
    assert_eq!(exit_n(code), 0, "stderr: {err}");
    assert!(err.is_empty(), "stderr: {err}");
    assert_eq!(out, format!("ashworks {}\n", env!("CARGO_PKG_VERSION")));

    let (code, out, err) = run_flex_strs(&[]);
    assert_eq!(exit_n(code), 2, "stdout: {out}");
    assert!(out.is_empty(), "stdout: {out}");
    assert!(err.contains("Usage: ashworks"), "stderr: {err}");
}

#[test]
fn subcommand_help_lists_subset_flags() {
    let (code, out, err) = run_flex_strs(&["build", "--help"]);
    assert_eq!(exit_n(code), 0, "stderr: {err}");
    assert!(err.is_empty(), "stderr: {err}");
    assert!(out.contains("Usage: ashworks build"), "stdout: {out}");
    for flag in [
        "--output",
        "--source-path",
        "--library-path",
        "--external-library-path",
        "--locale",
        "--theme",
        "--namespace",
        "--externs",
        "--includes",
        "--include-libraries",
        "--include-resource-bundles",
        "--runtime-shared-library-path",
        "--runtime-shared-libraries",
        "--rsl-domain",
        "--static-link-runtime-shared-libraries",
        "--include-inheritance-dependencies-only",
        "--benchmark",
        "--resource-bundle-list",
        "--use-network",
        "--default-size",
        "--default-background-color",
        "--default-script-limits",
        "--default-frame-rate",
        "--swf-version",
        "--link-report",
        "--target-player",
        "--flexlib",
        "--load-config",
        "--project",
        "--debug",
        "--optimize",
        "--strict",
        "--accessible",
        "--as3",
        "--es",
        "--warnings",
        "--keep-generated-actionscript",
        "--show-actionscript-warnings",
        "--show-binding-warnings",
        "--show-deprecation-warnings",
        "--omit-trace-statements",
        "--allow-source-path-overlap",
        "--keep-as3-metadata",
        "--define",
        "--jobs",
        "--incremental-cache-dir",
        "--generate-frame-loader",
        "--tools-locale",
        "--projector",
        "--raw-metadata",
        "--diagnostics-format",
        "--diagnostics-output",
        "--target",
    ] {
        assert!(out.contains(flag), "build help missing {flag}: {out}");
    }

    let (code, out, err) = run_flex_strs(&["check", "--help"]);
    assert_eq!(exit_n(code), 0, "stderr: {err}");
    assert!(err.is_empty(), "stderr: {err}");
    assert!(out.contains("Usage: ashworks check"), "stdout: {out}");
    assert!(out.contains("--diagnostics-format"), "stdout: {out}");
    assert!(
        !out.contains("--output <"),
        "check must not offer --output: {out}"
    );
}

#[test]
fn unknown_subcommand_flag_and_value_are_clap_errors() {
    let (code, out, err) = run_flex_strs(&["frobnicate"]);
    assert_eq!(exit_n(code), 2, "stdout: {out}");
    assert!(out.is_empty(), "stdout: {out}");
    assert!(err.contains("frobnicate"), "stderr: {err}");

    let (code, out, err) = run_flex_strs(&["build", "--frobnicate", "X.as"]);
    assert_eq!(exit_n(code), 2, "stdout: {out}");
    assert!(out.is_empty(), "stdout: {out}");
    assert!(err.contains("--frobnicate"), "stderr: {err}");

    let (code, _, err) = run_flex_strs(&["build", "--diagnostics-format=yaml", "X.as"]);
    assert_eq!(exit_n(code), 2, "stderr: {err}");
    assert!(err.contains("yaml"), "stderr: {err}");
}
