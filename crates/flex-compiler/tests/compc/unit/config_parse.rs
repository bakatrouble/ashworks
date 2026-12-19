//! `CompcArgs` parse matrix (FLEX-152 slice 3a): pins the current
//! `compc` CLI behavior (accept + reject forms, compat spellings,
//! `=`/space forms, list vars, help/version fields) against the
//! public [`CompcArgs::parse`] entry point, so the migration onto
//! the shared `flex-config` definitions is behavior-identical.
//! Driver-level behavior is covered by the other unit suites
//! through `flex_compiler::compc::run`.

use flex_compiler::compc::args::CompcArgs;

fn argv(raw: &[&str]) -> Vec<String> {
    raw.iter().map(std::string::ToString::to_string).collect()
}

fn parse_ok(raw: &[&str]) -> CompcArgs {
    CompcArgs::parse(&argv(raw))
        .unwrap_or_else(|e| panic!("expected accept for {raw:?}, got: {}", e.line))
}

fn parse_err(raw: &[&str], needle: &str) {
    let error = match CompcArgs::parse(&argv(raw)) {
        Ok(a) => panic!("expected rejection for {raw:?}, got {a:?}"),
        Err(error) => error,
    };
    assert!(
        error.line.contains(needle),
        "expected {needle:?} in rejection for {raw:?}, got: {}",
        error.line
    );
}

fn unknown(var: &str) -> String {
    format!("unknown configuration variable '{var}'")
}

fn only_once(var: &str) -> String {
    format!("configuration variable '{var}' must only be set once")
}

fn expected_one(var: &str) -> String {
    format!("configuration variable '{var}' expected 1 argument(s), got 0")
}

fn invalid(value: &str, var: &str) -> String {
    format!("invalid value '{value}' for configuration variable '{var}'")
}

/// Every row must accept (values spot-checked below); a dropped or
/// reshaped definition shows up as a rejection or a value mismatch.
const ACCEPT_CASES: &[&[&str]] = &[
    &[],
    &["-output=o.swc"],
    &["--output", "o.swc"],
    &["-o", "o.swc"],
    &["-o=o.swc"],
    &["-o+=o.swc"],
    &["-output="],
    &["--output=o.swc", "bare.as"],
    &["--", "-weird.as"],
    &["-directory"],
    &["-directory=true"],
    &["-directory=false"],
    &["-directory", "false", "-output=o.swc"],
    &["-version"],
    &["-version=true"],
    &["-version=false"],
    &["-version", "false"],
    &["-help"],
    &["-help=true"],
    &["-help=false"],
    &["-help", "xyz"],
    &["-flexlib=/opt/fx", "-configname=air"],
    &["-flexlib", "/opt/fx"],
    &["+flexlib=/opt/fx"],
    &["+flexlib", "/opt/fx"],
    &["+configname=air"],
    &["+configname", "air"],
    &["-flexlib="],
    &["-load-config=a.xml"],
    &["-load-config", "a.xml"],
    &["-load-config+=a.xml"],
    &["-load-config"],
    &["--load-config"],
    &["-load-config="],
    &["-load-config=a.xml", "-load-config=b.xml"],
    &["-include-classes"],
    &["-include-classes=Foo,Bar"],
    &["-include-classes", "Foo,Bar"],
    &["-include-classes+=Baz"],
    &["-include-classes", "Foo", "Bar"],
    &["-ic=Foo"],
    &["-ic", "Foo"],
    &["--ic=Foo"],
    &["-ic"],
    &["-include-sources=src"],
    &["-is=src"],
    &["-include-namespaces=http://x/ns,http://y/ns"],
    &["-in=http://x/ns"],
    &["-include-resource-bundles=b1,b2"],
    &["-ir=b1"],
    &["-include-file=NAME,path.txt"],
    &["-if=NAME,path.txt"],
    &["-if", "NAME,path.txt"],
    &["-compiler.include-libraries=a.swc,b.swc"],
    &["-compiler.include-libraries"],
    &["-include-libraries=a.swc"],
    &["-compiler.external-library-path=e.swc"],
    &["-external-library-path=e.swc"],
    &["-compiler.library-path=l.swc"],
    &["-library-path=l.swc"],
    &["-library-path"],
    &["-compiler.namespaces.namespace=u,m.xml"],
    &["-namespace=u,m.xml"],
    &["-compiler.source-path=x,y"],
    &["-source-path=x,y"],
    &["-source-path"],
    &["-link-report=r.txt"],
    &["-link-report", "r.txt"],
    &["-link-report="],
    &["-size-report=s.txt"],
    &["-diagnostics-format=json"],
    &["-diagnostics-format", "sarif"],
    &["-diagnostics-format=text"],
    &["-diagnostics-output=o.json"],
    &["--diagnostics-output="],
    &["-target-player=27.0"],
    &["-target-player", "27.0"],
    &["-locale=en_US,ja_JP"],
    &["-compiler.locale=ja_JP"],
    &["-locale", "en_US"],
    &["-locale"],
    &["-compiler.keep-as3-metadata=A,B"],
    &["-keep-as3-metadata=A"],
    &["-compute-digest"],
    &["-compute-digest=false"],
    &["-compute-digest", "false"],
    &["-debug"],
    &["-debug=false"],
    &["-debug", "false", "-output=o.swc"],
    &["-compiler.debug"],
    &["-compiler.debug=false"],
    &["-omit-trace-statements"],
    &["-omit-trace-statements=false"],
    &["-compiler.omit-trace-statements"],
    &["-compiler.omit-trace-statements=false"],
    &["-benchmark"],
    &["-benchmark=true"],
    &["-benchmark=xyz"],
    &["-benchmark", "xyz", "-output=o.swc"],
    &["-strict"],
    &["-strict=true"],
    &["-strict=false"],
    &["-strict=maybe"],
    &["-strict", "maybe", "-output=o.swc"],
    &["-verbose-stacktraces"],
    &["-verbose-stacktraces=true"],
    &["-verbose-stacktraces=maybe"],
    &["--incremental-cache-dir=/tmp/cache"],
    &["-incremental-cache-dir=/tmp/cache"],
    &["--incremental-cache-dir", "/tmp/cache"],
    // Port-only `--check` (same spelling/semantics as `mxmlc-cli`;
    // composed with TOML project library targets).
    &["--check"],
    &["-check"],
    &["--check=true"],
    &["-check=false"],
];

#[test]
fn check_flag_spellings_match_mxmlc() {
    // Same port-only spelling as `mxmlc-cli`: bare, single-dash Java
    // form, and `=<bool>` forms land on one field.
    for (raw, expected) in [
        (&["--check"][..], Some(true)),
        (&["-check"][..], Some(true)),
        (&["--check=true"][..], Some(true)),
        (&["--check=false"][..], Some(false)),
        (&["-check=false"][..], Some(false)),
    ] {
        let parsed = parse_ok(raw);
        assert_eq!(parsed.check, expected, "raw: {raw:?}");
        assert_eq!(parsed.is_check_mode(), expected.unwrap_or(false));
    }
    assert_eq!(CompcArgs::default().check, None);
    assert!(!CompcArgs::default().is_check_mode());
}

#[test]
fn matrix_accepts() {
    for raw in ACCEPT_CASES {
        let _ = parse_ok(raw);
    }
}

#[test]
fn matrix_rejects_unknown() {
    let cases: &[(&[&str], String)] = &[
        (&["-nope=1"], unknown("nope")),
        (&["--nope"], unknown("nope")),
        (&["-x"], unknown("x")),
        (&["-compiler.theme=x.css"], unknown("compiler.theme")),
        (&["-l", "libs"], unknown("l")),
        (&["-sp=src"], unknown("sp")),
        (&["-el=e.swc"], unknown("el")),
        (&["-project=flex.toml"], unknown("project")),
        (&["-swf-version=20"], unknown("swf-version")),
        (&["-dump-config=d.xml"], unknown("dump-config")),
        (&["-externs=a.B"], unknown("externs")),
        (&["-optimize=true"], unknown("optimize")),
        (&["-compiler.optimize=true"], unknown("compiler.optimize")),
        (&["-compiler.strict=true"], unknown("compiler.strict")),
        (
            &["-include-inheritance-dependencies-only=true"],
            unknown("include-inheritance-dependencies-only"),
        ),
        (&["-compiler.define=NS::x,1"], unknown("compiler.define")),
        (&["-target=src/A.mxml"], unknown("target")),
    ];
    for (raw, needle) in cases {
        parse_err(raw, needle);
    }
}

#[test]
fn matrix_rejects_duplicates_missing_and_invalid() {
    let cases: &[(&[&str], String)] = &[
        (&["-output=a.swc", "-output=b.swc"], only_once("output")),
        (&["-o=a.swc", "-output=b.swc"], only_once("output")),
        (&["-flexlib=a", "-flexlib=b"], only_once("flexlib")),
        (
            &["-target-player=1", "-target-player=2"],
            only_once("target-player"),
        ),
        (
            &["-link-report=a", "-link-report=b"],
            only_once("link-report"),
        ),
        (
            &["-diagnostics-format=json", "-diagnostics-format=text"],
            only_once("diagnostics-format"),
        ),
        (
            &["--debug=false", "--compiler.debug=true"],
            only_once("debug"),
        ),
        (&["-debug", "-debug"], only_once("debug")),
        (&["-directory", "-directory"], only_once("directory")),
        (&["-strict=a", "-strict=b"], only_once("strict")),
        (&["-benchmark=a", "-benchmark=b"], only_once("benchmark")),
        (
            &["-verbose-stacktraces=a", "-verbose-stacktraces=b"],
            only_once("verbose-stacktraces"),
        ),
        (
            &["--incremental-cache-dir=a", "--incremental-cache-dir=b"],
            only_once("incremental-cache-dir"),
        ),
        (&["-output"], expected_one("output")),
        (
            &["--incremental-cache-dir"],
            expected_one("incremental-cache-dir"),
        ),
        (&["-flexlib"], expected_one("flexlib")),
        (&["-link-report"], expected_one("link-report")),
        (&["-size-report"], expected_one("size-report")),
        (&["-target-player"], expected_one("target-player")),
        (&["-diagnostics-output"], expected_one("diagnostics-output")),
        (&["-configname"], expected_one("configname")),
        (&["-directory=maybe"], invalid("maybe", "directory")),
        (&["-version=maybe"], invalid("maybe", "version")),
        (&["--version=1"], invalid("1", "version")),
        (&["-help=maybe"], invalid("maybe", "help")),
        (
            &["-compute-digest=maybe"],
            invalid("maybe", "compute-digest"),
        ),
        (
            &["-diagnostics-format=yaml"],
            invalid("yaml", "diagnostics-format"),
        ),
    ];
    for (raw, needle) in cases {
        parse_err(raw, needle);
    }
}

#[test]
fn scalars_and_plus_tokens() {
    let parsed = parse_ok(&["+flexlib=/opt/fx", "+configname", "air", "-o=o.swc"]);
    assert_eq!(parsed.flexlib.as_deref(), Some("/opt/fx"));
    assert_eq!(parsed.configname.as_deref(), Some("air"));
    assert_eq!(parsed.output.as_deref(), Some("o.swc"));
    assert_eq!(parse_ok(&["-output="]).output.as_deref(), Some(""));
    assert_eq!(
        parse_ok(&["-target-player", "27.0"])
            .target_player
            .as_deref(),
        Some("27.0")
    );
    assert_eq!(
        parse_ok(&["-link-report="]).link_report.as_deref(),
        Some("")
    );
    assert_eq!(
        parse_ok(&["-size-report=s.txt"]).size_report.as_deref(),
        Some("s.txt")
    );
    assert_eq!(
        parse_ok(&["-diagnostics-output="])
            .diagnostics_output
            .as_deref(),
        Some("")
    );
    // Bare list bools/load-config accept with no values (compc arity).
    assert!(parse_ok(&["-load-config"]).load_config.is_empty());
    assert_eq!(
        parse_ok(&["-load-config="]).load_config,
        vec![String::new()]
    );
}

#[test]
fn bools_bare_equals_and_space() {
    // Bare/`=false` bools: a space-separated value is never consumed.
    assert!(parse_ok(&["-directory"]).directory);
    assert!(!parse_ok(&["-directory=false"]).directory);
    let parsed = parse_ok(&["-directory", "false", "-output=o.swc"]);
    assert!(parsed.directory);
    assert_eq!(parsed.output.as_deref(), Some("o.swc"));
    // help/version are optional-value bools: `=false` reads false,
    // the space form reads true and leaves the token bare.
    assert!(!parse_ok(&["-version=false"]).version);
    assert!(parse_ok(&["-version", "false"]).version);
    assert!(!parse_ok(&["-help=false"]).help);
    assert!(parse_ok(&["-help", "xyz"]).help);
    assert_eq!(parse_ok(&["-compute-digest"]).compute_digest, Some(true));
    assert_eq!(
        parse_ok(&["-compute-digest", "false"]).compute_digest,
        Some(true)
    );
    assert_eq!(parse_ok(&["-compiler.debug=false"]).debug, Some(false));
}

#[test]
fn lists_expand_raw_pairs_and_dual_spellings() {
    // Comma lists expand (trimming blanks); pairs stay verbatim.
    let parsed = parse_ok(&[
        "-include-classes=Foo, Bar,,Baz",
        "-include-file=NAME,path.txt",
        "-compiler.namespaces.namespace=u,m.xml",
        "-namespace=u2,m2.xml",
        "-include-namespaces=http://x/ns,http://y/ns",
    ]);
    assert_eq!(parsed.include_classes, ["Foo", "Bar", "Baz"]);
    assert_eq!(parsed.include_files, ["NAME,path.txt"]);
    assert_eq!(parsed.namespaces, ["u,m.xml", "u2,m2.xml"]);
    assert_eq!(parsed.include_namespaces, ["http://x/ns", "http://y/ns"]);
    // Dual Vec spellings append in argv order (single alias field).
    let parsed = parse_ok(&[
        "--compiler.locale=ja_JP",
        "--locale=en_US",
        "-compiler.source-path=x",
        "-source-path=y",
        "-compiler.source-path=z",
    ]);
    assert_eq!(parsed.locale, ["ja_JP", "en_US"]);
    assert_eq!(parsed.cli_locales(), ["ja_JP", "en_US"]);
    assert_eq!(parsed.source_path, ["x", "y", "z"]);
    // One space token per Vec occurrence; the rest stays bare.
    let parsed = parse_ok(&["-include-classes", "Foo", "Bar"]);
    assert_eq!(parsed.include_classes, ["Foo"]);
    // Bare Vec occurrence accepts with no values.
    assert!(parse_ok(&["-library-path"]).library_path.is_empty());
    assert!(
        parse_ok(&["-compiler.include-libraries"])
            .include_libraries
            .is_empty()
    );
}

#[test]
fn toggles_accept_any_string_but_reject_duplicates() {
    // benchmark/strict/verbose-stacktraces are accepted-and-ignored
    // optional strings in compc: `=maybe` is fine, bare is fine,
    // a second occurrence is a single-set error (matrix_rejects).
    for raw in [
        &["-benchmark=maybe"][..],
        &["-strict=maybe", "-output=o.swc"][..],
        &["-verbose-stacktraces", "-output=o.swc"][..],
    ] {
        let _ = parse_ok(raw);
    }
}
