//! Kit contract tests: numeric codes, env override order,
//! exact Java-text and JSON rendering, `-help` keyword
//! collection, `-jobs` semantics, and the usage engine over
//! a minimal table.

use std::ffi::OsString;

use flex_cli_kit::exit_code::ExitCode;
use flex_cli_kit::flags::{effective_jobs_value, help_keywords, jobs_error, parse_bool_value};
use flex_cli_kit::help::{HelpEntry, HelpTable, OptionRow, format_text, render_help, usage};
use flex_cli_kit::invocation::{Env, Invocation};
use flex_cli_kit::pool::resolve_threads;
use flex_cli_kit::report::{
    ByteSpan, Diagnostic, ReportFormat, Reporter, SpanLabel, resolve_color,
};
use flex_cli_kit::text_io::{absolute_path, io_strerror};

#[test]
fn exit_code_numbers_and_conversions() {
    assert_eq!(ExitCode::Success.as_i32(), 0);
    assert_eq!(ExitCode::Failure.as_i32(), 1);
    assert_eq!(ExitCode::Usage.as_i32(), 2);
    assert_eq!(ExitCode::Code(42).as_u8(), 42);
    assert_eq!(ExitCode::from_u8(0), ExitCode::Success);
    assert_eq!(ExitCode::from_u8(1), ExitCode::Failure);
    assert_eq!(ExitCode::from_u8(2), ExitCode::Usage);
    assert_eq!(ExitCode::from_u8(9), ExitCode::Code(9));
    // The legacy dispatch conversion: out-of-u8-range is 1.
    assert_eq!(ExitCode::from_i32(0), ExitCode::Success);
    assert_eq!(ExitCode::from_i32(3), ExitCode::Code(3));
    assert_eq!(ExitCode::from_i32(-1), ExitCode::Failure);
    assert_eq!(ExitCode::from_i32(256), ExitCode::Failure);
    let _code: std::process::ExitCode = ExitCode::Usage.into();
}

#[test]
fn env_overrides_win_over_process() {
    let env = Env::process().with_var("FLEX_KIT_TEST_VAR_X", "override");
    assert_eq!(env.var("FLEX_KIT_TEST_VAR_X").as_deref(), Some("override"));
    assert!(env.is_set("FLEX_KIT_TEST_VAR_X"));
    assert!(!env.is_set("FLEX_KIT_TEST_VAR_UNSET_XYZ"));
    let env = env.with_cwd("/somewhere/else");
    assert_eq!(env.cwd(), std::path::PathBuf::from("/somewhere/else"));
}

#[test]
fn invocation_arg_strings_are_lossy() {
    let mut out: Vec<u8> = Vec::new();
    let mut err: Vec<u8> = Vec::new();
    let inv = Invocation::new(
        vec![OsString::from("plain"), OsString::from("two words")],
        &mut out,
        &mut err,
    );
    assert_eq!(inv.arg_strings(), ["plain", "two words"]);
    assert_eq!(inv.args().len(), 2);
}

#[test]
fn reporter_java_text_is_byte_exact() {
    let mut out: Vec<u8> = Vec::new();
    let mut err: Vec<u8> = Vec::new();
    {
        let mut rep = Reporter::new(&mut out, &mut err);
        rep.error("bad thing");
        rep.error_blank("worse thing");
        rep.warning("heads up");
        rep.warning_blank("careful");
        rep.diagnostic(&Diagnostic::error("again").with_blank_line());
        rep.info("hello stdout");
    }
    assert_eq!(
        String::from_utf8(err).expect("utf8"),
        "Error: bad thing\nError: worse thing\n\nWarning: heads up\nWarning: careful\n\nError: again\n\n"
    );
    assert_eq!(String::from_utf8(out).expect("utf8"), "hello stdout\n");
}

#[test]
fn reporter_json_format() {
    let mut out: Vec<u8> = Vec::new();
    let mut err: Vec<u8> = Vec::new();
    let mut rep = Reporter::with_format(&mut out, &mut err, ReportFormat::Json);
    rep.error("quote \"me\"");
    rep.warning_blank("heads up");
    let text = String::from_utf8(err).expect("utf8");
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 2);
    assert_eq!(
        lines[0],
        "{\"message\":\"quote \\\"me\\\"\",\"severity\":\"error\"}"
    );
    assert_eq!(
        lines[1],
        "{\"message\":\"heads up\",\"severity\":\"warning\"}"
    );
}

#[test]
fn help_keywords_collection() {
    assert_eq!(help_keywords(Vec::<String>::new()), ["help"]);
    assert_eq!(
        help_keywords(["-list".to_string(), "--advanced".to_string()]),
        ["list", "advanced"]
    );
    assert_eq!(
        help_keywords(["-list".to_string(), "list".to_string(), "-x".to_string()]),
        ["list", "x"]
    );
}

#[test]
fn jobs_semantics() {
    assert_eq!(effective_jobs_value(None), 1);
    assert_eq!(effective_jobs_value(Some("auto")), {
        std::thread::available_parallelism().map_or(1, std::num::NonZero::get)
    });
    assert_eq!(effective_jobs_value(Some("4")), 4);
    assert_eq!(effective_jobs_value(Some("0")), 1);
    assert!(jobs_error("auto").is_none());
    assert!(jobs_error("1024").is_none());
    assert_eq!(
        jobs_error("1025").as_deref(),
        Some("variable jobs specifies illegal value '1025'")
    );
    assert!(jobs_error("banana").is_some());
    assert_eq!(resolve_threads(0, 10), 0);
    assert_eq!(resolve_threads(8, 3), 3);
    assert_eq!(resolve_threads(8, 0), 1);
}

#[test]
fn bool_value_parsing() {
    assert_eq!(parse_bool_value("-bold", "TRUE"), Ok(true));
    assert_eq!(parse_bool_value("-bold", "false"), Ok(false));
    assert_eq!(
        parse_bool_value("-bold", "maybe"),
        Err("invalid boolean value 'maybe' for -bold".to_string())
    );
}

fn entry(name: &str, arg_count: i32, description: &str) -> HelpEntry {
    HelpEntry {
        name: name.to_string(),
        arg_count,
        arg_names: vec!["value".to_string()],
        is_bool: arg_count == 0,
        is_hidden: false,
        is_advanced: false,
        allow_multiple: false,
        description: description.to_string(),
        reverse_alias: None,
    }
}

#[test]
fn usage_engine_over_minimal_table() {
    let vars = vec![
        entry("tool.input", 1, "the input file"),
        entry("version", 0, "display the build version of the program"),
        entry("help", -1, "help text"),
    ];
    let table = HelpTable {
        vars: &vars,
        syntax: "Usage: tool [options]",
        advanced_syntax: "Usage: tool [options] (advanced form)",
        default_var: Some("tool.input"),
        fallback_entry: None,
        resolve: &|name: &str| match name {
            "input" => "tool.input".to_string(),
            other => other.to_string(),
        },
        compare: &std::cmp::Ord::cmp,
    };
    // list: names only, sorted.
    assert_eq!(
        usage(&["list".to_string()], &table),
        "-help [value] [...]\n-tool.input <value>\n-version\n"
    );
    // syntax + advanced switch.
    let syntax = usage(&["syntax".to_string()], &table);
    assert!(syntax.starts_with("Usage: tool [options]\n"), "{syntax}");
    let advanced = usage(&["syntax".to_string(), "advanced".to_string()], &table);
    assert!(advanced.contains("(advanced form)"), "{advanced}");
    // no match.
    assert_eq!(
        usage(&["zzz".to_string()], &table),
        "no keywords matched.\n"
    );
    // details carry the default-variable tag; render_help wraps.
    let help = render_help(
        "BANNER\n",
        &["details".to_string(), "input".to_string()],
        &table,
    );
    assert!(help.starts_with("BANNER\n\n\n"), "{help:?}");
    assert!(help.contains("-tool.input <value>\n"), "{help}");
    assert!(help.contains("(default variable)"), "{help}");
    assert!(help.ends_with('\n'));
}

#[test]
fn option_rows_render_with_minimum_padding() {
    let rows = [
        OptionRow {
            spec: "-a, -alias",
            metavar: Some("<name>"),
            help: "set the alias",
        },
        OptionRow {
            spec: "-aaa, -advanced-anti-aliasing",
            metavar: Some("[true|false]"),
            help: "toggle it",
        },
    ];
    assert_eq!(
        flex_cli_kit::help::render_option_rows(&rows, 29),
        "  -a, -alias <name>             - set the alias\n  -aaa, -advanced-anti-aliasing [true|false] - toggle it\n"
    );
}

#[test]
fn format_text_wraps_at_columns() {
    assert!(format_text("", 78).is_empty());
    // The reference algorithm flushes the final line whole
    // when it lands the remainder ("three four" at width 10).
    assert_eq!(
        format_text("one two three four", 10),
        ["one two", "three four"]
    );
    assert_eq!(format_text("a\nb", 78), ["a", "b"]);
}

#[test]
fn text_io_helpers() {
    let err = std::io::Error::from_raw_os_error(2);
    assert!(
        !io_strerror(&err).contains("os error"),
        "{}",
        io_strerror(&err)
    );
    assert_eq!(
        absolute_path("rel/file.txt", std::path::Path::new("/cwd/here")),
        "/cwd/here/rel/file.txt"
    );
    assert_eq!(
        absolute_path("/abs/file.txt", std::path::Path::new("/cwd")),
        "/abs/file.txt"
    );
}

#[test]
fn byte_span_line_col_and_token() {
    // café (é = 2 bytes, 1 cell) + 変数 (3 bytes, 2 cells each)
    // precede the token on line 2: char column 16, byte 30.
    let source = "package {\n  var caf\u{e9}\u{5909}\u{6570} = missingThing;\n}\n";
    assert_eq!(ByteSpan::line_col(source, 30), Some((2, 16)));
    assert_eq!(
        ByteSpan::token_at_line_col(source, 2, 16),
        Some(ByteSpan::new(30, 42))
    );
    assert_eq!(
        ByteSpan::at_line_col(source, 2, 16, 4),
        Some(ByteSpan::new(30, 34))
    );
    assert_eq!(ByteSpan::token_at_line_col(source, 9, 1), None);
    assert_eq!(ByteSpan::at_line_col(source, 0, 1, 1), None);
    assert_eq!(ByteSpan::line_col(source, 20), None); // inside `é`
}

fn pretty_fixture() -> (Diagnostic, String) {
    let source = "package {\n  var caf\u{e9}\u{5909}\u{6570} = missingThing;\n}\n".to_string();
    let span = ByteSpan::new(30, 42);
    let diagnostic = Diagnostic::error("Definition missingThing could not be found.")
        .with_code("E0321")
        .with_label(SpanLabel::primary(
            Some("T.as".to_string()),
            Some(source.clone()),
            span,
            "not found here",
        ))
        .with_note("imports are checked first");
    (diagnostic, source)
}

#[test]
fn reporter_pretty_golden() {
    let (diagnostic, _source) = pretty_fixture();
    let mut out: Vec<u8> = Vec::new();
    let mut err: Vec<u8> = Vec::new();
    {
        let mut rep = Reporter::with_format(&mut out, &mut err, ReportFormat::Pretty);
        rep.diagnostic(&diagnostic);
    }
    assert_eq!(
        String::from_utf8(err).expect("utf8"),
        "error[E0321]: Definition missingThing could not be found.\n  \u{256d}\u{25b8} T.as:2:16\n  \u{2502}\n2 \u{2502}   var caf\u{e9}\u{5909}\u{6570} = missingThing;\n  \u{2502}                  \u{2501}\u{2501}\u{2501}\u{2501}\u{2501}\u{2501}\u{2501}\u{2501}\u{2501}\u{2501}\u{2501}\u{2501} not found here\n  \u{2502}\n  \u{2570} note: imports are checked first\n"
    );
}

#[test]
fn reporter_short_and_pretty_fallback() {
    let (diagnostic, _source) = pretty_fixture();
    let mut out: Vec<u8> = Vec::new();
    let mut err: Vec<u8> = Vec::new();
    {
        let mut rep = Reporter::with_format(&mut out, &mut err, ReportFormat::Short);
        rep.diagnostic(&diagnostic);
        // Spanless diagnostics fall back to the short form
        // in pretty mode (same one-line shape, no location).
        let mut pretty = Reporter::with_format(&mut out, &mut err, ReportFormat::Pretty);
        pretty.warning("heads up");
        pretty.error_blank("worse thing");
    }
    assert_eq!(
        String::from_utf8(err).expect("utf8"),
        "T.as:2:16: error[E0321]: Definition missingThing could not be found.\nT.as:2:16: note: imports are checked first\nwarning: heads up\nerror: worse thing\n"
    );
}

#[test]
fn reporter_pretty_color_switch() {
    let (diagnostic, _source) = pretty_fixture();
    let render = |color: bool| {
        let mut out: Vec<u8> = Vec::new();
        let mut err: Vec<u8> = Vec::new();
        let mut rep =
            Reporter::with_format_and_color(&mut out, &mut err, ReportFormat::Pretty, color);
        rep.diagnostic(&diagnostic);
        String::from_utf8(err).expect("utf8")
    };
    assert!(!render(false).contains('\u{1b}'), "plain must not color");
    assert!(render(true).contains('\u{1b}'), "styled must color");
    assert!(resolve_color(false, true));
    assert!(!resolve_color(true, true));
    assert!(!resolve_color(false, false));
    assert_eq!(ReportFormat::parse("pretty"), Some(ReportFormat::Pretty));
    assert_eq!(ReportFormat::parse("short"), Some(ReportFormat::Short));
    assert_eq!(ReportFormat::parse("json"), Some(ReportFormat::Json));
    assert_eq!(ReportFormat::parse("text"), Some(ReportFormat::JavaText));
    assert_eq!(ReportFormat::parse("sarif"), None);
}

#[test]
fn reporter_json_extended_fields_only_when_carried() {
    let (diagnostic, _source) = pretty_fixture();
    let mut out: Vec<u8> = Vec::new();
    let mut err: Vec<u8> = Vec::new();
    {
        let mut rep = Reporter::with_format(&mut out, &mut err, ReportFormat::Json);
        rep.diagnostic(&diagnostic.clone().with_location("T.as", Some(2), Some(16)));
    }
    let text = String::from_utf8(err).expect("utf8");
    let value: serde_json::Value = serde_json::from_str(text.trim()).expect("json");
    assert_eq!(value["code"], "E0321");
    assert_eq!(value["file"], "T.as");
    assert_eq!(value["line"], 2);
    assert_eq!(value["column"], 16);
    assert_eq!(value["notes"][0], "imports are checked first");
    assert_eq!(value["labels"][0]["start"], 30);
    assert_eq!(value["labels"][0]["end"], 42);
    assert_eq!(value["labels"][0]["message"], "not found here");
    assert_eq!(value["labels"][0]["primary"], true);
    // Source text never rides in JSON (records stay small).
    assert!(!text.contains("package"), "{text}");
}
