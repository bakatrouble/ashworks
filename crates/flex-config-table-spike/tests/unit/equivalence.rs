//! Legacy-grammar equivalence: prototype table parser vs the
//! current `CompcArgs::parse` (normalize + derive clap + error
//! scraping) on shared argv cases. Accept cases compare every
//! mapped field; reject cases compare the structured error
//! kind and variable name extracted from the oracle's line.

use flex_config_table_spike::buffer::ParseError;
use flex_config_table_spike::legacy::parse_legacy;
use flex_config_table_spike::table::PROTOTYPE_TABLE;
use flex_config_table_spike::view::PrototypeView;
use flex_compiler::compc::args::CompcArgs;

fn argv(raw: &[&str]) -> Vec<String> {
    raw.iter().map(std::string::ToString::to_string).collect()
}

fn quoted_after(line: &str, marker: &str) -> Option<String> {
    let at = line.find(marker)?;
    let rest = &line[at..];
    let open = rest.find('\'')?;
    let after = &rest[open + 1..];
    let close = after.find('\'')?;
    Some(after[..close].to_string())
}

/// (kind, var, value) classification of an oracle error line.
fn oracle_kind(line: &str) -> (&'static str, String, Option<String>) {
    if line.contains("must only be set once") {
        (
            "duplicate",
            quoted_after(line, "configuration variable").unwrap_or_default(),
            None,
        )
    } else if line.contains("expected 1 argument") {
        (
            "missing",
            quoted_after(line, "configuration variable").unwrap_or_default(),
            None,
        )
    } else if line.contains("invalid value") {
        (
            "invalid",
            quoted_after(line, "for configuration variable").unwrap_or_default(),
            quoted_after(line, "invalid value"),
        )
    } else {
        (
            "unknown",
            quoted_after(line, "unknown configuration variable").unwrap_or_default(),
            None,
        )
    }
}

fn prototype_kind(error: &ParseError) -> (&'static str, String, Option<String>) {
    match error {
        ParseError::UnknownVariable(name) => ("unknown", name.clone(), None),
        ParseError::Duplicate(var) => ("duplicate", var.clone(), None),
        ParseError::MissingValue(var) => ("missing", var.clone(), None),
        ParseError::InvalidValue { value, var } => ("invalid", var.clone(), Some(value.clone())),
    }
}

/// Fields both parsers expose, compared exactly. (`strict` and
/// `verbose-stacktraces` are accepted-and-dropped by the oracle's
/// `into_compc`, so they are asserted on the buffer only.)
fn assert_same_fields(raw: &[&str], oracle: &CompcArgs, view: &PrototypeView) {
    let t = &view.toggles;
    let s = &view.shared;
    assert_eq!(
        t.compute_digest, oracle.compute_digest,
        "{raw:?} compute_digest"
    );
    assert_eq!(t.debug, oracle.debug, "{raw:?} debug");
    assert_eq!(
        t.omit_trace_statements, oracle.omit_trace_statements,
        "{raw:?} omit"
    );
    assert_eq!(t.jobs, oracle.jobs, "{raw:?} jobs");
    assert_eq!(t.benchmark, oracle.benchmark, "{raw:?} benchmark");
    assert_eq!(
        t.benchmark_compiler_details, oracle.benchmark_compiler_details,
        "{raw:?} benchmark_compiler_details"
    );
    assert_eq!(
        t.allow_source_path_overlap, oracle.allow_source_path_overlap,
        "{raw:?} allow_source_path_overlap"
    );
    assert_eq!(
        t.incremental_cache_dir, oracle.incremental_cache_dir,
        "{raw:?} incr"
    );
    assert_eq!(t.watch, oracle.watch, "{raw:?} watch");
    assert_eq!(s.output, oracle.output, "{raw:?} output");
    assert_eq!(
        s.diagnostics_format, oracle.diagnostics_format,
        "{raw:?} format"
    );
    assert_eq!(s.flexlib, oracle.flexlib, "{raw:?} flexlib");
    assert_eq!(s.configname, oracle.configname, "{raw:?} configname");
    assert_eq!(s.load_config, oracle.load_config, "{raw:?} load_config");
}

const ACCEPT_CASES: &[&[&str]] = &[
    &[],
    &["-output=o.swc"],
    &["--output", "o.swc"],
    &["-o", "o.swc"],
    &["-o=o.swc"],
    &["-o+=o.swc"],
    &["-output="],
    &["-output", "-"],
    &["--output=o.swc", "bare.as"],
    &["--", "-weird.as"],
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
    &["--load-config+=a.xml"],
    &["-load-config"],
    &["-load-config="],
    &["-load-config=a.xml", "-load-config=b.xml"],
    &["-load-config", "-output=o.swc"],
    &["-diagnostics-format=json"],
    &["-diagnostics-format", "sarif"],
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
    &["-compiler.omit-trace-statements=false"],
    &["-benchmark"],
    &["-benchmark=true"],
    &["-benchmark=xyz"],
    &["-benchmark", "xyz", "-output=o.swc"],
    &["-strict"],
    &["-strict=true"],
    &["-strict=maybe"],
    &["-strict", "maybe", "-output=o.swc"],
    &["-verbose-stacktraces"],
    &["-verbose-stacktraces=maybe"],
    &["--incremental-cache-dir=/tmp/cache"],
    &["--incremental-cache-dir", "/tmp/cache"],
    &["-watch"],
    &["-watch=false"],
    &["-jobs"],
    &["--jobs"],
    &["-j"],
    &["-jobs=auto"],
    &["-jobs=4"],
    &["--jobs=2"],
    &["-j=3"],
    &["-jobs="],
    &["--jobs", "4"],
    &["-compiler.allow-source-path-overlap=true"],
    &["+flexlib=/opt/fx", "+configname", "air", "-o=o.swc"],
    &["+rate=30"],
    &["++flexlib=/opt"],
];

#[test]
fn legacy_accepts_match_oracle() {
    for raw in ACCEPT_CASES {
        let oracle = CompcArgs::parse(&argv(raw))
            .unwrap_or_else(|e| panic!("oracle rejects {raw:?}: {}", e.line));
        let buffer = parse_legacy(PROTOTYPE_TABLE, &argv(raw))
            .unwrap_or_else(|e| panic!("prototype rejects {raw:?}: {e}"));
        let view = PrototypeView::from_buffer(&buffer).expect("typed view");
        assert_same_fields(raw, &oracle, &view);
        // Bare optional toggles: present in the buffer even
        // though the oracle field reads None (asserted above via
        // benchmark=None cases).
        if raw.contains(&"-benchmark") {
            assert!(buffer.is_present("benchmark"), "{raw:?} benchmark present");
        }
        if raw.contains(&"-strict") {
            assert!(buffer.is_present("strict"), "{raw:?} strict present");
        }
    }
}

const REJECT_CASES: &[&[&str]] = &[
    &["-nope=1"],
    &["--nope"],
    &["-x"],
    &["-compiler.theme=x.css"],
    &["-l", "libs"],
    &["-sp=src"],
    &["-el=e.swc"],
    &["-compiler.strict=true"],
    &["-allow-source-path-overlap=true"],
    &["--allow-source-path-overlap=true"],
    &["-oout.swc"],
    &["-j4"],
    &["-5"],
    &["--=x"],
    &["-output=a.swc", "-output=b.swc"],
    &["-o=a.swc", "--output=b.swc"],
    &["--debug=false", "--compiler.debug=true"],
    &["-debug", "-debug"],
    &["-strict=a", "-strict=b"],
    &["-benchmark=a", "-benchmark=b"],
    &["-verbose-stacktraces=a", "-verbose-stacktraces=b"],
    &["-jobs=1", "-j=2"],
    &["+flexlib=/opt", "+flexlib=/other"],
    &["-flexlib=/a", "+flexlib=/b"],
    &["-output"],
    &["-flexlib"],
    &["+flexlib"],
    &["--output", "-debug"],
    &["-output", "-5"],
    &["-debug=maybe"],
    &["-debug=1"],
    &["-debug=TRUE"],
    &["-debug="],
    &["-diagnostics-format=yaml"],
    &["-diagnostics-format="],
    &["-watch=maybe"],
    &["-compute-digest=maybe"],
];

#[test]
fn legacy_rejects_match_oracle() {
    for raw in REJECT_CASES {
        let oracle_line = match CompcArgs::parse(&argv(raw)) {
            Ok(_) => panic!("oracle accepts {raw:?}"),
            Err(e) => e.line,
        };
        let (okind, ovar, ovalue) = oracle_kind(&oracle_line);
        let error = match parse_legacy(PROTOTYPE_TABLE, &argv(raw)) {
            Ok(_) => panic!("prototype accepts {raw:?}"),
            Err(e) => e,
        };
        let (pkind, pvar, pvalue) = prototype_kind(&error);
        assert_eq!(pkind, okind, "{raw:?} kind (oracle: {oracle_line:?})");
        // `--=x` is the one case where the oracle's text scraping
        // yields the placeholder '?'; the table parser reports
        // the empty name structurally. Kind must still match.
        if *raw != ["--=x"] {
            assert_eq!(pvar, ovar, "{raw:?} var (oracle: {oracle_line:?})");
        }
        assert_eq!(pvalue, ovalue, "{raw:?} invalid value");
    }
}

#[test]
fn legacy_positionals_and_tokens() {
    let buffer = parse_legacy(
        PROTOTYPE_TABLE,
        &argv(&["-debug", "false", "+rate=30", "--", "-weird.as"]),
    )
    .expect("parse");
    assert_eq!(buffer.positionals(), ["false", "-weird.as"]);
    assert_eq!(
        buffer.custom_tokens(),
        [("rate".to_string(), "30".to_string())]
    );
    // `+=` occurrence flags are recorded for list rows.
    let buffer = parse_legacy(
        PROTOTYPE_TABLE,
        &argv(&["-load-config+=a.xml", "-load-config=b.xml"]),
    )
    .expect("parse");
    assert_eq!(buffer.append_occurrences("load_config"), [true, false]);
}
