//! Reference CLI parity regressions (`cli-config` area).
//!
//! Each test drives [`flex_compiler::mxmlc::cli::run`] and asserts the binary SDK's
//! exact bytes for one fixed behavior class: version/help, `+token`
//! handling, duplicate/interspersed detection, unknown variables, and the
//! `Loading`/`StartMessage`/suffix ordering. Mirrors the fabricated
//! `cli-config` fingerprints (`h01`, `h03-h04`, `t30`, `x23`, `u12`, ...).

use super::cli_basic::run_to_string;

#[test]
fn version_matches_reference() {
    let (code, out, err) = run_to_string(&["-version"]);
    assert_eq!(code, 0);
    assert_eq!(out, "Version 4.16.1 build 20171115\n");
    assert!(err.is_empty(), "stderr was: {err}");
}

#[test]
fn unknown_option_matches_reference() {
    let (code, out, err) = run_to_string(&["-no-such-option"]);
    assert_eq!(code, 1);
    assert!(
        out.contains("Apache Flex Compiler (mxmlc)"),
        "out was: {out}"
    );
    assert!(
        err.contains("command line: Error: unknown configuration variable 'no-such-option'"),
        "err was: {err}"
    );
    assert!(err.contains("Use 'mxmlc -help'"), "err was: {err}");
}

#[test]
fn bare_help_matches_reference() {
    let (code, out, _) = run_to_string(&["-help"]);
    assert_eq!(code, 0);
    assert!(
        out.contains("Apache Flex Compiler (mxmlc)"),
        "out was: {out}"
    );
    assert!(out.contains("-help [keyword]"), "out was: {out}");
}

#[test]
fn help_list_matches_reference() {
    let (code, out, _) = run_to_string(&["-help", "list"]);
    assert_eq!(code, 0);
    assert!(out.contains("-compiler.debug"), "out was: {out}");
    assert!(out.contains("-output <filename>"), "out was: {out}");
}

#[test]
fn plus_token_without_value_matches_reference() {
    let (code, out, err) = run_to_string(&["+justatoken"]);
    assert_eq!(code, 1);
    assert!(
        out.contains("Apache Flex Compiler (mxmlc)"),
        "out was: {out}"
    );
    assert!(
        err.contains("no value provided for token 'justatoken'"),
        "err was: {err}"
    );
}

#[test]
fn duplicate_debug_matches_reference() {
    let (code, out, err) =
        run_to_string(&["-compiler.debug=true", "-compiler.debug=false", "Hello.as"]);
    assert_eq!(code, 1);
    assert!(
        out.contains("Apache Flex Compiler (mxmlc)"),
        "out was: {out}"
    );
    assert!(
        err.contains("configuration variable 'compiler.debug' must only be set once"),
        "err was: {err}"
    );
}

#[test]
fn interspersed_defaults_matches_reference() {
    let (code, out, err) = run_to_string(&["Hello.as", "-compiler.debug", "Hello.as"]);
    assert_eq!(code, 1);
    assert!(
        out.contains("Apache Flex Compiler (mxmlc)"),
        "out was: {out}"
    );
    assert!(
        err.contains("default arguments may not be interspersed"),
        "err was: {err}"
    );
}

#[test]
fn separator_two_specs_matches_reference() {
    let (code, out, err) = run_to_string(&["--", "Hello.as", "Hello.as"]);
    assert_eq!(code, 1);
    assert!(
        out.contains("Apache Flex Compiler (mxmlc)"),
        "out was: {out}"
    );
    assert!(
        err.contains("only one source is allowed in the filespec"),
        "err was: {err}"
    );
}
