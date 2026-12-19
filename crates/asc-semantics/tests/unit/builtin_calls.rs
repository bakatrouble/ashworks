//! FLEX-328 (R3): table-driven builtin-call arity.
//!
//! One error fixture per [`BUILTIN_CALLS`] row in
//! `tests/fabricated/builtin_errors/<name>.as`; the fixture set must
//! equal the table set (Rascal's directory-auditable coverage model).
//! Expected texts are the reference-`mxmlc` wordings probed against
//! the bin SDK (2026-12-20): globals reject excess arguments only,
//! conversions require exactly one (too-few span = callee, too-many
//! span = first excess argument).

use asc_parser::parser::parse;
use asc_semantics::semantics::validate::check_sources;
use asc_semantics::semantics::{Resolution, Resolver, Severity};
use asc_semantics::typed::builtin_calls::builtin_kind;
use asc_semantics::typed::{BUILTIN_CALLS, BuiltinKind, CallKind};
use std::collections::BTreeSet;
use std::path::PathBuf;

/// Repo root via runtime env (never compile-time baked, FLEX-262):
/// nextest sets `CARGO_MANIFEST_DIR` per test binary; fall back to
/// walking up from the cwd.
fn repo_root() -> PathBuf {
    if let Ok(dir) = std::env::var("CARGO_MANIFEST_DIR") {
        let mut path = PathBuf::from(dir);
        for _ in 0..4 {
            if path.join("tests/fabricated/builtin_errors").is_dir() {
                return path;
            }
            path.pop();
        }
    }
    let mut path = std::env::current_dir().expect("cwd");
    loop {
        if path.join("tests/fabricated/builtin_errors").is_dir() {
            return path;
        }
        assert!(path.pop(), "builtin_errors dir not found from cwd");
    }
}

/// (fixture stem, expected message fragment, excess-arg text or
/// callee name for the span column) — Java-probed ground truth.
const EXPECTED: &[(&str, &str, &str)] = &[
    ("parseInt", "Expected no more than 2.", "3"),
    ("parseFloat", "Expected no more than 1.", "2"),
    ("isNaN", "Expected no more than 1.", "2"),
    ("isFinite", "Expected no more than 1.", "2"),
    ("decodeURI", "Expected no more than 1.", "2"),
    ("encodeURI", "Expected no more than 1.", "2"),
    ("decodeURIComponent", "Expected no more than 1.", "2"),
    ("encodeURIComponent", "Expected no more than 1.", "2"),
    ("escape", "Expected no more than 1.", "2"),
    ("unescape", "Expected no more than 1.", "2"),
    ("int", "Expected 1.", "int"),
    ("uint", "Expected 1.", "uint"),
    ("Number", "Expected 1.", "Number"),
    ("String", "Expected 1.", "String"),
    ("Boolean", "Expected 1.", "Boolean"),
];

fn resolve_strict(src: &str) -> Resolution {
    let mut resolver = Resolver::new();
    resolver.set_strict(true);
    resolver.add_source("Test.as", &parse(src).expect("fixture parses"));
    resolver.finish()
}

fn arity_errors(resolution: &Resolution) -> Vec<(String, u32, u32)> {
    resolution
        .diagnostics
        .iter()
        .filter(|d| {
            d.severity == Severity::Error && d.message.contains("Incorrect number of arguments")
        })
        .map(|d| {
            (
                d.message
                    .split(" [at ")
                    .next()
                    .unwrap_or(&d.message)
                    .to_string(),
                d.span.line,
                d.span.column,
            )
        })
        .collect()
}

#[test]
fn fixture_set_equals_table_set() {
    let dir = repo_root().join("tests/fabricated/builtin_errors");
    let fixtures: BTreeSet<String> = std::fs::read_dir(&dir)
        .expect("read builtin_errors")
        .filter_map(Result::ok)
        .filter(|e| e.path().extension().is_some_and(|x| x == "as"))
        .map(|e| {
            e.path()
                .file_stem()
                .expect("stem")
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    let table: BTreeSet<String> = BUILTIN_CALLS.iter().map(|r| r.name.to_string()).collect();
    assert_eq!(fixtures, table, "one fixture per BUILTIN_CALLS row");
    let expected: BTreeSet<String> = EXPECTED.iter().map(|(n, _, _)| (*n).to_string()).collect();
    assert_eq!(expected, table, "test expectations cover the table");
}

#[test]
fn each_fixture_errors_in_both_passes_with_java_span() {
    let dir = repo_root().join("tests/fabricated/builtin_errors");
    for (name, fragment, span_text) in EXPECTED {
        let src = std::fs::read_to_string(dir.join(format!("{name}.as"))).expect("read fixture");
        let line = src.lines().nth(3).expect("call line");
        let col =
            u32::try_from(line.rfind(span_text).expect("span text") + 1).expect("column fits");
        let want = format!("Incorrect number of arguments.  {fragment}");

        let resolver_errs = arity_errors(&resolve_strict(&src));
        assert_eq!(resolver_errs.len(), 1, "{name}: resolver {resolver_errs:?}");
        assert_eq!(resolver_errs[0].0, want, "{name}: resolver text");
        assert_eq!(
            (resolver_errs[0].1, resolver_errs[0].2),
            (4, col),
            "{name}: resolver span"
        );

        let diags = check_sources(&[("Test.as", src.as_str())], true);
        let hits: Vec<_> = diags
            .iter()
            .filter(|d| d.body.contains("Incorrect number of arguments"))
            .collect();
        assert_eq!(hits.len(), 1, "{name}: validate {diags:?}");
        assert_eq!(hits[0].body, want, "{name}: validate text");
        assert_eq!(
            (hits[0].line, hits[0].col),
            (4, col),
            "{name}: validate span"
        );
    }
}

#[test]
fn valid_builtin_forms_stay_silent() {
    let ok_calls = [
        "parseInt()",
        "parseInt(\"ff\")",
        "parseInt(\"ff\", 16)",
        "parseFloat(\"1.5\")",
        "isNaN(1)",
        "isFinite(1)",
        "decodeURI(\"a\")",
        "encodeURIComponent(\"a\")",
        "escape(\"a\")",
        "unescape(\"a\")",
        "int(\"3\")",
        "uint(\"3\")",
        "Number(\"3\")",
        "String(3)",
        "Boolean(1)",
        "trace()",
        "trace(1, 2, 3)",
    ];
    for call in ok_calls {
        let src = format!(
            "package {{ public class T {{ public function T():void {{ var x:Object = {call}; }} }} }}"
        );
        let errs = arity_errors(&resolve_strict(&src));
        assert!(errs.is_empty(), "{call}: resolver {errs:?}");
        let diags = check_sources(&[("Test.as", src.as_str())], true);
        assert!(
            diags.iter().all(|d| !d.body.contains("Incorrect number")),
            "{call}: validate {diags:?}"
        );
    }
}

#[test]
fn conversions_reject_excess_and_off_strict_suppresses() {
    let src =
        "package { public class T { public function T():void { var x:Object = int(1, 2); } } }";
    let errs = arity_errors(&resolve_strict(src));
    assert_eq!(errs.len(), 1, "resolver: {errs:?}");
    assert_eq!(
        errs[0].0,
        "Incorrect number of arguments.  Expected no more than 1."
    );
    let diags = check_sources(&[("Test.as", src)], true);
    assert_eq!(
        diags
            .iter()
            .filter(|d| d.body.contains("Incorrect number"))
            .count(),
        1,
        "validate: {diags:?}"
    );

    // `-strict=false` suppresses table arity in both passes, like the
    // signature-based checks (`useStaticSemantics()`).
    let mut resolver = Resolver::new();
    resolver.add_source("Test.as", &parse(src).expect("parses"));
    let off = resolver.finish();
    assert!(
        arity_errors(&off).is_empty(),
        "off-strict resolver must stay silent"
    );
    assert!(
        check_sources(&[("Test.as", src)], false)
            .iter()
            .all(|d| !d.body.contains("Incorrect number")),
        "off-strict validate must stay silent"
    );
}

#[test]
fn shadowed_names_never_hit_the_table() {
    // Local binding shadows the builtin.
    let local = "package { public class T { public function m():void { var parseInt:Function; parseInt(1, 2, 3, 4); } } }";
    // User top-level function shadows it (checked against its own sig).
    let top = "package { function parseInt(a:int, b:int, c:int, d:int):void {} public class T { public function m():void { parseInt(1, 2, 3, 4); } } }";
    // Enclosing-class method shadows it.
    let member = "package { public class T { public function parseInt(a:int, b:int, c:int):void {} public function m():void { parseInt(1, 2, 3); } } }";
    // Member calls never hit the bare-name table.
    let dotted =
        "package { public class T { public function m(o:*):void { o.parseInt(1, 2, 3); } } }";
    for src in [local, top, member, dotted] {
        let errs = arity_errors(&resolve_strict(src));
        assert!(
            errs.is_empty(),
            "resolver must stay silent: {src} -> {errs:?}"
        );
        let diags = check_sources(&[("Test.as", src)], true);
        assert!(
            diags.iter().all(|d| !d.body.contains("Incorrect number")),
            "validate must stay silent: {src} -> {diags:?}"
        );
    }
}

#[test]
fn lowering_publishes_builtin_kinds() {
    let src = "package { public class T { public function m():void { trace(1, 2, 3); var a:Object = parseInt(\"ff\", 16); var b:Object = int(\"3\"); helper(); var parseInt2:Function; } } }";
    let mut resolver = Resolver::new();
    resolver.add_source("Test.as", &parse(src).expect("parses"));
    let lowering = resolver.lowering(None, None);
    let kind_of = |name: &str| {
        lowering
            .calls
            .iter()
            .find(|c| c.name == name && c.kind == CallKind::Bare)
            .map(|c| c.builtin)
            .unwrap_or_else(|| panic!("bare call {name} recorded"))
    };
    assert_eq!(kind_of("trace"), Some(BuiltinKind::Trace));
    assert_eq!(kind_of("parseInt"), Some(BuiltinKind::GlobalFunction));
    assert_eq!(kind_of("int"), Some(BuiltinKind::Conversion));
    assert_eq!(kind_of("helper"), None);
    assert_eq!(builtin_kind("trace"), Some(BuiltinKind::Trace));
    assert_eq!(builtin_kind("nosuch"), None);
}

#[test]
fn lowering_shadowed_bare_calls_carry_no_builtin_kind() {
    // Local function value named like a builtin.
    let local =
        "package { public class T { public function m():void { var trace:Function; trace(1); } } }";
    let mut resolver = Resolver::new();
    resolver.add_source("Test.as", &parse(local).expect("parses"));
    let lowering = resolver.lowering(None, None);
    let call = lowering
        .calls
        .iter()
        .find(|c| c.name == "trace" && c.kind == CallKind::Bare)
        .expect("trace call recorded");
    assert_eq!(call.builtin, None, "local shadow must not publish Trace");

    // Enclosing-class method named like a builtin.
    let member = "package { public class T { public function parseInt(a:int, b:int, c:int):void {} public function m():void { parseInt(1, 2, 3); } } }";
    let mut resolver = Resolver::new();
    resolver.add_source("Test.as", &parse(member).expect("parses"));
    let lowering = resolver.lowering(None, None);
    let call = lowering
        .calls
        .iter()
        .find(|c| c.name == "parseInt" && c.kind == CallKind::Bare)
        .expect("parseInt call recorded");
    assert_eq!(
        call.builtin, None,
        "class-method shadow must not publish a kind"
    );
}
