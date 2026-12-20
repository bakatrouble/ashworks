//! Saved link-report XML parsing (`parse_link_report`): the public
//! reader shares the `first_divergence` walk, so these pin the
//! render→parse round-trip, the strict-size/lenient-mod split, and
//! saved-text → why-linked equality with the in-memory report.
use flex_linker::{
    LinkReport, LinkReportParseError, ReportScript, analyze_why_linked, parse_link_report,
    render_link_report, render_why_linked,
};

fn script(
    name: &str,
    modtime: i64,
    size: u64,
    optimized_size: u64,
    definitions: &[&str],
    prereqs: &[&str],
    references: &[&str],
) -> ReportScript {
    ReportScript {
        name: name.to_string(),
        modtime,
        size,
        optimized_size,
        defs: definitions
            .iter()
            .map(std::string::ToString::to_string)
            .collect(),
        pres: prereqs
            .iter()
            .map(std::string::ToString::to_string)
            .collect(),
        deps: references
            .iter()
            .map(std::string::ToString::to_string)
            .collect(),
    }
}

fn sample_report() -> LinkReport {
    LinkReport {
        scripts: vec![
            script(
                "b.as",
                123,
                10,
                8,
                &["b"],
                &["Object"],
                // Duplicates and a `*` spec: the renderer sorts,
                // dedupes, and drops non-link ids (see render).
                &["AS3", "AS3", "flash.display.*"],
            ),
            script("a&b.as", 0, 5, 5, &["a&b"], &[], &[]),
        ],
        externals: vec!["Object".to_string(), "Object".to_string()],
        missing: vec!["gone:Thing".to_string()],
    }
}

#[test]
fn parse_round_trips_rendered_report() {
    let parsed = parse_link_report(&render_link_report(&sample_report())).expect("round-trip");
    // Scripts sorted by name, ids sorted/deduped, `*` spec gone,
    // entities unescaped, externals deduped by the renderer's sort.
    assert_eq!(
        parsed.scripts,
        [
            script("a&b.as", 0, 5, 5, &["a&b"], &[], &[]),
            script("b.as", 123, 10, 8, &["b"], &["Object"], &["AS3"]),
        ]
    );
    assert_eq!(parsed.externals, ["Object"]);
    assert_eq!(parsed.missing, ["gone:Thing"]);
}

#[test]
fn parse_render_is_fixed_point() {
    let once = render_link_report(&sample_report());
    let twice = render_link_report(&parse_link_report(&once).expect("parse once"));
    assert_eq!(once, twice);
}

#[test]
fn parse_tolerates_normalized_mod_placeholder() {
    let text = "<report>\n  <scripts>\n    <script name=\"a\" mod=\"<MOD>\" size=\"3\" optimizedsize=\"2\">\n      <def id=\"a\" />\n    </script>\n  </scripts>\n  <external-defs>\n  </external-defs>\n</report>\n";
    let parsed = parse_link_report(text).expect("normalized mod parses");
    assert_eq!(parsed.scripts.len(), 1);
    assert_eq!(parsed.scripts[0].modtime, 0);
    assert_eq!(parsed.scripts[0].size, 3);
    assert_eq!(parsed.scripts[0].optimized_size, 2);
}

#[test]
fn parse_reads_self_closing_empty_script() {
    let text = "<report><scripts><script name=\"E.as\" mod=\"1\" size=\"3\" optimizedsize=\"3\" /></scripts><external-defs /></report>";
    let parsed = parse_link_report(text).expect("self-closing script parses");
    assert_eq!(parsed.scripts, [script("E.as", 1, 3, 3, &[], &[], &[])]);
}

#[test]
fn malformed_xml_errors_cleanly() {
    for (text, needle) in [
        ("not xml <", "syntax error"),
        (
            "<report><scripts><script name=\"a\" mod=\"0\" size=\"1\" optimizedsize=\"1\">",
            "unclosed <script> \"a\"",
        ),
        (
            "<report><scripts><script name=\"a\" mod=\"0\" size=\"abc\" optimizedsize=\"1\"></script></scripts></report>",
            "script \"a\" size=\"abc\" is not a u64",
        ),
        (
            "<report><scripts><script name=\"a\" mod=\"0\" optimizedsize=\"1\"></script></scripts></report>",
            "script \"a\" size=\"\" is not a u64",
        ),
    ] {
        let err = parse_link_report(text).expect_err("malformed must err");
        assert!(
            err.to_string().starts_with("invalid link report XML:"),
            "{err}"
        );
        assert!(
            matches!(&err, LinkReportParseError::Invalid(m) if m.contains(needle)),
            "expected {needle:?} in {err:?} for {text:?}"
        );
    }
}

fn diamond_report() -> LinkReport {
    LinkReport {
        scripts: vec![
            script("Shared.as", 0, 30, 25, &["d:Shared"], &[], &[]),
            script("B.as", 0, 20, 20, &["b:B"], &[], &["d:Shared"]),
            script("Root.as", 0, 100, 80, &["app:Main"], &[], &["a:A", "b:B"]),
            script("A.as", 0, 10, 9, &["a:A"], &[], &["d:Shared"]),
            script("Other.as", 0, 50, 50, &["other:Main"], &[], &["d:Shared"]),
        ],
        externals: vec!["Object".to_string()],
        missing: vec![],
    }
}

#[test]
fn saved_report_why_linked_rendering_matches_in_memory() {
    let in_memory = diamond_report();
    let saved = parse_link_report(&render_link_report(&in_memory)).expect("saved parses");
    for roots in [
        Vec::<String>::new(),
        vec!["app:Main".to_string(), "Other.as".to_string()],
    ] {
        let from_memory = render_why_linked(&analyze_why_linked(&in_memory, &roots));
        let from_saved = render_why_linked(&analyze_why_linked(&saved, &roots));
        assert_eq!(from_saved, from_memory, "roots={roots:?}");
    }
}
