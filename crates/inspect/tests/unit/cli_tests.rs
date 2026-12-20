//! CLI exit codes (0 equal/ok, 1 different, 2 error) and output.

use ash_inspect::cli::{ParseFailure, parse_args, run};
use ash_inspect::dump::AbcSection;

use crate::fixture::{Variant, manual_swf, rich_swf, temp_path};

fn run_cli(args: &[&str]) -> (u8, String, String) {
    let owned: Vec<String> = args.iter().map(|a| (*a).to_owned()).collect();
    let mut out = String::new();
    let mut err = String::new();
    let code = run(&owned, &mut out, &mut err);
    (code, out, err)
}

#[test]
fn dump_exit_codes_and_json() {
    let good = temp_path("cli-good.swf");
    std::fs::write(&good, rich_swf(&Variant::default())).unwrap();
    let good_s = good.to_string_lossy().into_owned();

    let (code, out, err) = run_cli(&["dump", &good_s]);
    assert_eq!(code, 0, "dump ok: {err}");
    assert!(out.contains("code=82 DoAbc2"), "dump text: {out}");

    let (code, out, _) = run_cli(&["dump", &good_s, "--json"]);
    assert_eq!(code, 0);
    assert!(out.contains("\"tag_count\""));
    assert!(out.contains("\"abc0:body0:method1:doInit\""));

    let (code, out, _) = run_cli(&["dump", &good_s, "--abc"]);
    assert_eq!(code, 0);
    assert!(out.contains("abc_units: 1"));

    let (code, _, err) = run_cli(&["dump"]);
    assert_eq!(code, 2, "missing file arg: {err}");
    let (code, _, _) = run_cli(&["dump", &good_s, "--bogus"]);
    assert_eq!(code, 2, "unknown flag");
    let missing = temp_path("cli-missing.swf").to_string_lossy().into_owned();
    let (code, _, err) = run_cli(&["dump", &missing]);
    assert_eq!(code, 2, "missing file: {err}");
    let _ = std::fs::remove_file(&good);
}

#[test]
fn diff_exit_codes_text_and_json() {
    let a = temp_path("cli-a.swf");
    let b = temp_path("cli-b.swf");
    let pitch = temp_path("cli-pitch.swf");
    std::fs::write(&a, rich_swf(&Variant::default())).unwrap();
    std::fs::write(&b, rich_swf(&Variant::default())).unwrap();
    let variant = Variant {
        symbol_id: 2,
        ..Variant::default()
    };
    std::fs::write(&pitch, rich_swf(&variant)).unwrap();
    let (a_s, b_s, pitch_s) = (
        a.to_string_lossy().into_owned(),
        b.to_string_lossy().into_owned(),
        pitch.to_string_lossy().into_owned(),
    );

    let (code, out, err) = run_cli(&["diff", &a_s, &b_s]);
    assert_eq!(code, 0, "identical diff: {err}");
    assert!(out.contains("equal: true"), "{out}");

    let (code, out, _) = run_cli(&["diff", &a_s, &pitch_s]);
    assert_eq!(code, 1, "different diff must exit 1");
    assert!(out.contains("equal: false"), "{out}");
    assert!(out.contains("field=symbols"), "{out}");
    assert!(out.contains("1=Main"), "{out}");

    let (code, out, _) = run_cli(&["diff", &a_s, &pitch_s, "--json"]);
    assert_eq!(code, 1);
    assert!(out.contains("\"equal\": false"), "{out}");
    assert!(out.contains("\"field\": \"symbols\""), "{out}");
    let _ = (a_s, b_s, pitch_s);
    let _ = std::fs::remove_file(&a);
    let _ = std::fs::remove_file(&b);
    let _ = std::fs::remove_file(&pitch);
}

#[test]
fn malformed_and_usage_exit_2() {
    let bad = temp_path("cli-bad.swf");
    std::fs::write(&bad, b"junkjunkjunk").unwrap();
    let bad_s = bad.to_string_lossy().into_owned();
    let good = temp_path("cli-good2.swf");
    std::fs::write(&good, manual_swf()).unwrap();
    let good_s = good.to_string_lossy().into_owned();

    let (code, _, err) = run_cli(&["dump", &bad_s]);
    assert_eq!(code, 2, "malformed dump: {err}");
    let (code, _, err) = run_cli(&["diff", &good_s, &bad_s]);
    assert_eq!(code, 2, "malformed diff: {err}");
    assert!(err.contains("diff"), "{err}");

    let (code, out, _) = run_cli(&["--help"]);
    assert_eq!(code, 0);
    assert!(out.contains("ashworks inspect diff"), "{out}");
    let (code, _, _) = run_cli(&[]);
    assert_eq!(code, 2, "no command");
    let (code, _, _) = run_cli(&["frobnicate", &good_s]);
    assert_eq!(code, 2, "unknown command");
    let (code, _, _) = run_cli(&["diff", &good_s]);
    assert_eq!(code, 2, "diff needs two files");
    let _ = std::fs::remove_file(&bad);
    let _ = std::fs::remove_file(&good);
}

#[test]
fn parse_dump_leaf_flags_symbolic_wins() {
    let owned: Vec<String> = ["dump", "x.swf", "--abc-symbolic", "--abc", "--json"]
        .iter()
        .map(|s| (*s).to_string())
        .collect();
    let ash_inspect::cli::ParsedCommand::Dump(leaf) = parse_args(&owned).expect("dump parse")
    else {
        panic!("expected dump command");
    };
    assert_eq!(leaf.files, ["x.swf"]);
    assert_eq!(leaf.options.abc, AbcSection::Symbolic);
    assert!(leaf.options.json);
    assert!(!leaf.options.tags);
    assert!(!leaf.help);
}

#[test]
fn parse_diff_accepts_shared_leaf_flags() {
    let owned: Vec<String> = ["diff", "a.swf", "b.swf", "--json", "--tags"]
        .iter()
        .map(|s| (*s).to_string())
        .collect();
    let ash_inspect::cli::ParsedCommand::Diff(leaf) = parse_args(&owned).expect("diff parse")
    else {
        panic!("expected diff command");
    };
    assert_eq!(leaf.files, ["a.swf", "b.swf"]);
    assert!(leaf.options.json);
    assert!(leaf.options.tags);
}

#[test]
fn parse_swc_dump_and_unknowns() {
    let owned: Vec<String> = ["swc", "dump", "x.swc"]
        .iter()
        .map(|s| (*s).to_string())
        .collect();
    let ash_inspect::cli::ParsedCommand::SwcDump(leaf) =
        parse_args(&owned).expect("swc dump parse")
    else {
        panic!("expected swc dump command");
    };
    assert_eq!(leaf.files, ["x.swc"]);

    let bad: Vec<String> = ["dump", "x.swf", "--bogus"]
        .iter()
        .map(|s| (*s).to_string())
        .collect();
    assert_eq!(
        parse_args(&bad),
        Err(ParseFailure::UnknownOption("--bogus".to_string()))
    );

    let unknown: Vec<String> = ["frobnicate"].iter().map(|s| (*s).to_string()).collect();
    assert_eq!(
        parse_args(&unknown),
        Err(ParseFailure::UnknownCommand {
            name: "frobnicate".to_string(),
            swc: false,
        })
    );
    let unknown_swc: Vec<String> = ["swc", "frobnicate"]
        .iter()
        .map(|s| (*s).to_string())
        .collect();
    assert_eq!(
        parse_args(&unknown_swc),
        Err(ParseFailure::UnknownCommand {
            name: "frobnicate".to_string(),
            swc: true,
        })
    );
    assert_eq!(parse_args(&[]), Err(ParseFailure::Empty));
}

#[test]
fn linked_leaf_renders_saved_report() {
    let report = temp_path("cli-linked.xml");
    std::fs::write(
        &report,
        "<report>\n  <scripts>\n    <script name=\"Root.as\" mod=\"0\" size=\"100\" optimizedsize=\"80\">\n      <def id=\"app:Main\" />\n      <dep id=\"a:A\" />\n    </script>\n    <script name=\"A.as\" mod=\"0\" size=\"10\" optimizedsize=\"10\">\n      <def id=\"a:A\" />\n      <dep id=\"d:Shared\" />\n    </script>\n    <script name=\"Shared.as\" mod=\"0\" size=\"30\" optimizedsize=\"30\">\n      <def id=\"d:Shared\" />\n    </script>\n  </scripts>\n  <external-defs>\n  </external-defs>\n</report>\n",
    )
    .unwrap();
    let report_s = report.to_string_lossy().into_owned();

    let (code, out, err) = run_cli(&["linked", &report_s]);
    assert_eq!(code, 0, "linked ok: {err}");
    assert!(
        out.contains("Root.as --[a:A]--> A.as --[d:Shared]--> Shared.as"),
        "{out}"
    );
    assert!(out.contains("package app scripts=1 size=100"), "{out}");

    let (code, out, _) = run_cli(&["linked", &report_s, "--root", "app:Main"]);
    assert_eq!(code, 0);
    assert!(out.contains("roots_inferred=false"), "{out}");

    let (code, _, _) = run_cli(&["linked"]);
    assert_eq!(code, 2, "linked needs one file");
    let bad = temp_path("cli-linked-bad.xml");
    std::fs::write(&bad, b"not xml <").unwrap();
    let bad_s = bad.to_string_lossy().into_owned();
    let (code, _, err) = run_cli(&["linked", &bad_s]);
    assert_eq!(code, 2, "malformed linked: {err}");
    assert!(err.contains("linked"), "{err}");
    let (code, _, _) = run_cli(&["linked", &report_s, "--bogus"]);
    assert_eq!(code, 2, "unknown linked flag");
    let _ = std::fs::remove_file(&report);
    let _ = std::fs::remove_file(&bad);
}

#[test]
fn linked_two_files_delta_exit_codes() {
    let before_xml = "<report><scripts>\
        <script name=\"Root.as\" mod=\"0\" size=\"100\" optimizedsize=\"80\"><def id=\"app:Main\" /><dep id=\"a:A\" /></script>\
        <script name=\"A.as\" mod=\"0\" size=\"10\" optimizedsize=\"10\"><def id=\"a:A\" /></script>\
        </scripts><external-defs /></report>";
    let after_xml = "<report><scripts>\
        <script name=\"Root.as\" mod=\"0\" size=\"100\" optimizedsize=\"80\"><def id=\"app:Main\" /><dep id=\"a:A\" /></script>\
        <script name=\"A.as\" mod=\"0\" size=\"15\" optimizedsize=\"12\"><def id=\"a:A\" /></script>\
        </scripts><external-defs /></report>";
    let before = temp_path("cli-linked-before.xml");
    let after = temp_path("cli-linked-after.xml");
    std::fs::write(&before, before_xml).unwrap();
    std::fs::write(&after, after_xml).unwrap();
    let (before_s, after_s) = (
        before.to_string_lossy().into_owned(),
        after.to_string_lossy().into_owned(),
    );

    // Resized script: delta renders and exits 1 (diff convention).
    let (code, out, err) = run_cli(&["linked", &before_s, &after_s]);
    assert_eq!(code, 1, "delta present must exit 1: {err}");
    assert!(out.contains("why-linked-diff equal=false"), "{out}");
    assert!(
        out.contains("script changed A.as size_delta=+5 optimized_size_delta=+2"),
        "{out}"
    );

    // Identical pair: empty delta, exit 0. Single file still renders
    // the full why-linked analysis (byte-identical single-file form).
    let (code, out, _) = run_cli(&["linked", &before_s, &before_s]);
    assert_eq!(code, 0);
    assert!(out.contains("why-linked-diff equal=true"), "{out}");
    let (code, out, _) = run_cli(&["linked", &before_s]);
    assert_eq!(code, 0);
    assert!(out.contains("why-linked scripts=2"), "{out}");

    // Malformed second file and too many files: exit 2.
    let bad = temp_path("cli-linked-diff-bad.xml");
    std::fs::write(&bad, b"not xml <").unwrap();
    let bad_s = bad.to_string_lossy().into_owned();
    let (code, _, err) = run_cli(&["linked", &before_s, &bad_s]);
    assert_eq!(code, 2, "malformed second file: {err}");
    assert!(err.contains("linked"), "{err}");
    let (code, _, _) = run_cli(&["linked", &before_s, &after_s, &before_s]);
    assert_eq!(code, 2, "three files must error");
    let _ = std::fs::remove_file(&before);
    let _ = std::fs::remove_file(&after);
    let _ = std::fs::remove_file(&bad);
}

#[test]
fn repeated_boolean_flags_accepted() {
    let good = temp_path("cli-repeat.swf");
    std::fs::write(&good, rich_swf(&Variant::default())).unwrap();
    let good_s = good.to_string_lossy().into_owned();
    let (code, out, err) = run_cli(&["dump", &good_s, "--json", "--json"]);
    assert_eq!(code, 0, "repeated --json: {err}");
    assert!(out.contains("\"tag_count\""), "{out}");
    let (code, out, _) = run_cli(&["dump", "-h", "-h"]);
    assert_eq!(code, 0);
    assert!(out.contains("ashworks inspect diff"), "{out}");
    let _ = std::fs::remove_file(&good);
}
