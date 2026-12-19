//! Alias-pair equivalence matrix for `compc` (FLEX-161): `compc`
//! already single-homes each variable (leaf compat + dotted clap
//! alias, or dotted compat + leaf alias); this pins that both
//! spellings (`-x`, `--x`, `-compiler.x`, `--compiler.x`) land on
//! the one field, dual single-set spellings reject, dual list
//! spellings append in argv order, and the held missing spellings
//! (`-l`/`-sp`/`-el`, `compiler.theme`, `compiler.as3`,
//! `compiler.strict`) keep their slice-3a reject behavior (Java
//! accepts them — probes C1-C13 in `docs/workflow/config-crate.md`;
//! adding fields to `compc` is a feature slice, not this collapse).

use flex_compiler::compc::args::CompcArgs;

fn argv(raw: &[&str]) -> Vec<String> {
    raw.iter().map(std::string::ToString::to_string).collect()
}

fn parse_ok(raw: &[&str]) -> CompcArgs {
    CompcArgs::parse(&argv(raw))
        .unwrap_or_else(|e| panic!("expected accept for {raw:?}, got: {}", e.line))
}

fn parse_err_contains(raw: &[&str], needle: &str) {
    let error = CompcArgs::parse(&argv(raw)).expect_err("expected rejection");
    assert!(
        error.line.contains(needle),
        "expected {needle:?} in rejection for {raw:?}, got: {}",
        error.line
    );
}

/// Single-set bool pairs (`debug`, `omit-trace-statements`): each
/// spelling alone sets the field; mixed/repeated dual rejects.
#[test]
fn bool_pairs_equivalent_and_dual_rejects() {
    for form in [
        "-debug=false",
        "--debug=false",
        "-compiler.debug=false",
        "--compiler.debug=false",
    ] {
        assert_eq!(parse_ok(&[form]).debug, Some(false), "{form}");
    }
    assert_eq!(parse_ok(&["-debug"]).debug, Some(true));
    assert_eq!(parse_ok(&["-compiler.debug"]).debug, Some(true));
    parse_err_contains(
        &["--debug=false", "--compiler.debug=true"],
        "configuration variable 'debug' must only be set once",
    );
    parse_err_contains(
        &["-compiler.debug=true", "-compiler.debug=false"],
        "configuration variable 'debug' must only be set once",
    );

    for form in [
        "-omit-trace-statements=false",
        "--omit-trace-statements=false",
        "-compiler.omit-trace-statements=false",
        "--compiler.omit-trace-statements=false",
    ] {
        assert_eq!(
            parse_ok(&[form]).omit_trace_statements,
            Some(false),
            "{form}"
        );
    }
    parse_err_contains(
        &[
            "-omit-trace-statements=true",
            "-compiler.omit-trace-statements=false",
        ],
        "must only be set once",
    );
}

/// List pairs: both spellings append in argv order (interleaved
/// included), with compc's `0..=1` per-occurrence arity unchanged.
#[test]
fn list_pairs_append_argv_order() {
    let parsed = parse_ok(&[
        "-compiler.source-path=x",
        "-source-path=y",
        "-compiler.source-path=z",
    ]);
    assert_eq!(parsed.source_path, ["x", "y", "z"]);

    let parsed = parse_ok(&["--compiler.locale=ja_JP", "--locale=en_US"]);
    assert_eq!(parsed.locale, ["ja_JP", "en_US"]);
    assert_eq!(parsed.cli_locales(), ["ja_JP", "en_US"]);

    let parsed = parse_ok(&["-compiler.library-path=a", "-library-path=b"]);
    assert_eq!(parsed.library_path, ["a", "b"]);

    let parsed = parse_ok(&[
        "-compiler.external-library-path=a",
        "-external-library-path=b",
    ]);
    assert_eq!(parsed.external_library_path, ["a", "b"]);

    let parsed = parse_ok(&["-compiler.keep-as3-metadata=A", "-keep-as3-metadata=B"]);
    assert_eq!(parsed.keep_as3_metadata, ["A", "B"]);

    let parsed = parse_ok(&["-compiler.namespaces.namespace=u1,m1", "-namespace=u2,m2"]);
    assert_eq!(parsed.namespaces, ["u1,m1", "u2,m2"]);
}

/// Held spellings keep slice-3a rejects (see module doc); unknown
/// spellings reject unchanged.
#[test]
fn held_spellings_unchanged() {
    for (raw, var) in [
        (&["-l", "libs"][..], "l"),
        (&["-sp=src"][..], "sp"),
        (&["-el=e.swc"][..], "el"),
        (&["-compiler.theme=x.css"][..], "compiler.theme"),
        (&["-compiler.as3=true"][..], "compiler.as3"),
        (&["-compiler.strict=true"][..], "compiler.strict"),
        (&["-nope=1"][..], "nope"),
    ] {
        parse_err_contains(raw, &format!("unknown configuration variable '{var}'"));
    }
}
