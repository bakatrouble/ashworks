//! Java-derived `CommandLineConfigurator` semantics (config-probe
//! adaptation).
//!
//! Java references (`modules/compiler/src/java/flex2/compiler/config/
//! CommandLineConfigurator.java`):
//! - `parse`: `--` assigns the remaining tokens to the default var
//!   (`file-specs` for `mxmlc`); without a default var it drops back
//!   to START mode and following tokens parse fresh (the probe's
//!   line-101 arm — the CLI always has a default var, so the
//!   no-default arm has no `mxmlc` counterpart).
//! - `parse` fixed-arg vars: `-define` takes exactly 2 arguments; an
//!   under-supplied `-define=ONLYONE` (end-of-args check) or
//!   `-define ONLYONE -debug=true` (EXEC terminator) throws
//!   `IncorrectArgumentCount` before any config file loads.
//! - `usage`/`brief`/`getSyntaxDescription`: help topics render per
//!   keyword set; the syntax description documents the default var
//!   (`file-specs`) and the `--` terminator. A sole `advanced`
//!   keyword lists every variable in Java (`usage` lines 416-417) —
//!   the port's topic dispatch has no sole-`advanced` body
//!   (recorded gap in `docs/workflow/probe-adaptation.md`), so only
//!   captured topic sets are asserted here.
//!
//! Rust equivalents are the `mxmlc-cli` driver (define arity check
//! before config load, `BadDefinition` shape check at commit) and
//! the captured help topics in `cli/help.rs`.

use super::cli_basic::run_to_string;

#[test]
fn define_underflow_equals_form_is_arity_error() {
    // `-define=ONLYONE` at EOF: expected 2 argument(s), got 1 — a
    // CLI-parse error with the StartMessage on stdout and no
    // config `Loading` line.
    let (code, out, err) = run_to_string(&["-define=ONLYONE"]);
    assert_eq!(code, 1);
    assert!(
        out.contains("Apache Flex Compiler (mxmlc)"),
        "out was: {out}"
    );
    assert!(
        err.contains("configuration variable 'compiler.define' expected 2 argument(s), got 1"),
        "err was: {err}"
    );
    assert!(err.contains("Use 'mxmlc -help'"), "err was: {err}");
}

#[test]
fn define_underflow_space_form_is_arity_error() {
    // Space form `-define ONLYONE -debug=true`: the next option
    // terminates the fixed-arg run early — same arity error.
    let (code, _, err) = run_to_string(&["-define", "ONLYONE", "-debug=true"]);
    assert_eq!(code, 1);
    assert!(
        err.contains("configuration variable 'compiler.define' expected 2 argument(s), got 1"),
        "err was: {err}"
    );
}

#[test]
fn define_valid_shape_passes_arity_and_bad_shape_is_definition_error() {
    // `CONFIG::name,value` satisfies arity (2 parts) and shape; the
    // run proceeds to the missing target file.
    let (code, _, err) = run_to_string(&["-define=CONFIG::debugging,true", "Missing.as"]);
    assert_eq!(code, 1);
    assert!(
        !err.contains("expected 2 argument"),
        "arity must pass, err was: {err}"
    );
    assert!(err.contains("Missing.as"), "err was: {err}");
    // Two parts without `::` pass arity but fail the definition
    // shape check (`BadDefinition` at commit time).
    let (code, _, err) = run_to_string(&["-define=foo,true", "Missing.as"]);
    assert_eq!(code, 1);
    assert!(
        err.contains("must be of the form 'NAMESPACE::name,value'"),
        "err was: {err}"
    );
}

#[test]
fn separator_assigns_rest_to_default_var() {
    // `--` terminates named options: `-debug=true` after it is a
    // file-spec (the default var), not a flag — the run fails to
    // read it as a source file.
    let (code, _, err) = run_to_string(&["--", "-debug=true"]);
    assert_eq!(code, 1);
    assert!(err.contains("-debug=true"), "err was: {err}");
    assert!(
        !err.contains("unknown configuration variable 'debug'"),
        "must not parse as a variable, err was: {err}"
    );
}

#[test]
fn help_topics_render_captured_sets() {
    // usage(advanced+define+details): captured topic body naming the
    // define variable with its (advanced) marker.
    let (code, out, _) = run_to_string(&["-help", "advanced", "define", "details"]);
    assert_eq!(code, 0);
    assert!(
        out.contains("-compiler.define <name> <value>"),
        "out was: {out}"
    );
    assert!(out.contains("(advanced,"), "out was: {out}");
    // brief/getSyntaxDescription ("syntax" topic): documents the
    // default var (`file-specs`) and the `--` terminator.
    let (code, out, _) = run_to_string(&["-help", "syntax"]);
    assert_eq!(code, 0);
    assert!(out.contains("'file-specs' variable"), "out was: {out}");
    assert!(
        out.contains("terminate processing of named"),
        "out was: {out}"
    );
    // Keyword topic for a single ordinary variable.
    let (code, out, _) = run_to_string(&["-help", "debug"]);
    assert_eq!(code, 0);
    assert!(out.contains("-compiler.debug"), "out was: {out}");
    assert!(out.contains("alias -debug"), "out was: {out}");
}
