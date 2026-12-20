//! Legacy-argv forwarding for the folded standalone tools:
//! `digest`/`font`/`deps` invocations using legacy spellings
//! (single-dash, dotted, `+token`, `-help`/`-version`) reach
//! the tool libraries verbatim with the former binaries'
//! output and exit codes, while modern GNU spellings and
//! real clap `--help` keep working. The visible aliases
//! (`format`/`fontswf`/`swcdepends`) resolve to the same
//! subcommands.

use super::{exit_n, run_flex_strs};

#[test]
fn digest_legacy_help_and_version_forward_verbatim() {
    let (code, out, err) = run_flex_strs(&["digest", "-help", "list"]);
    assert_eq!(exit_n(code), 0, "stderr: {err}");
    assert!(err.is_empty(), "stderr: {err}");
    assert!(out.starts_with("Apache Flex Compiler (digest)\n"), "{out}");
    assert!(out.contains("-digest.swc-path <path-element>"), "{out}");

    let (code, out, err) = run_flex_strs(&["digest", "-version"]);
    assert_eq!(exit_n(code), 0, "stderr: {err}");
    assert_eq!(out, "Version 4.16.1 build 20171115\n");
}

#[test]
fn digest_legacy_flags_reach_the_library() {
    let missing_rsl = "/nonexistent-dir-xyz/rsl.bin";
    let (code, _out, err) = run_flex_strs(&[
        "digest",
        "-rsl-file",
        missing_rsl,
        "-swc-path",
        "/nonexistent-dir-xyz/a.swc",
    ]);
    assert_eq!(exit_n(code), 1, "stderr: {err}");
    assert!(err.contains(missing_rsl), "stderr: {err}");
}

#[test]
fn font_legacy_help_forwards_verbatim() {
    for subcommand in ["font", "fontswf"] {
        let (code, out, err) = run_flex_strs(&[subcommand, "-help"]);
        assert_eq!(exit_n(code), 0, "{subcommand} stderr: {err}");
        assert!(
            out.contains("fontswf [options] <Font File>"),
            "{subcommand} stdout: {out}"
        );
    }
}

#[test]
fn deps_legacy_help_and_version_forward_verbatim() {
    let (code, out, err) = run_flex_strs(&["deps", "-help", "list"]);
    assert_eq!(exit_n(code), 0, "stderr: {err}");
    assert!(
        out.starts_with("Apache Flex Compiler (swcdepends)\n"),
        "{out}"
    );
    assert!(out.contains("-dependency.show-types"), "{out}");

    let (code, out, err) = run_flex_strs(&["swcdepends", "-version"]);
    assert_eq!(exit_n(code), 0, "stderr: {err}");
    assert_eq!(out, "Version 4.16.1 build 20171115\n");
}

#[test]
fn modern_help_and_aliases_still_parse_as_clap() {
    let (code, out, err) = run_flex_strs(&["fontswf", "--help"]);
    assert_eq!(exit_n(code), 0, "stderr: {err}");
    assert!(out.contains("Usage: ashworks font"), "stdout: {out}");

    let (code, out, err) = run_flex_strs(&["format", "--help"]);
    assert_eq!(exit_n(code), 0, "stderr: {err}");
    assert!(out.contains("Usage: ashworks fmt"), "stdout: {out}");

    let (code, out, err) = run_flex_strs(&["swcdepends", "--help"]);
    assert_eq!(exit_n(code), 0, "stderr: {err}");
    assert!(out.contains("Usage: ashworks deps"), "stdout: {out}");
}
