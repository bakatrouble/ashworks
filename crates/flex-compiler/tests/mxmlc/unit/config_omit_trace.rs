//! `compiler.omit-trace-statements` CLI surface for `mxmlc`: the
//! canonical dotted spelling and the prefix-less alias both parse
//! into one field, bare is true and never eats the file-spec, and
//! giving both spellings rejects (FLEX-161; Java single-set).

use flex_compiler::mxmlc::cli::config_args::mxmlc_args::MxmlcArgs;

fn argv(raw: &[&str]) -> Vec<String> {
    raw.iter().map(std::string::ToString::to_string).collect()
}

fn parse_ok(raw: &[&str]) -> MxmlcArgs {
    MxmlcArgs::parse_compat(&argv(raw))
        .unwrap_or_else(|e| panic!("expected accept for {raw:?}, got: {}", e.render()))
}

#[test]
fn omit_trace_spellings_and_resolved_accessor() {
    let parsed = parse_ok(&["-compiler.omit-trace-statements", "Main.mxml"]);
    assert_eq!(parsed.compiler.omit_trace_value(), Some(true));
    assert_eq!(parsed.file_specs, vec!["Main.mxml"]);
    assert_eq!(
        parse_ok(&["-compiler.omit-trace-statements=false", "Main.mxml"])
            .compiler
            .omit_trace_value(),
        Some(false)
    );
    assert_eq!(
        parse_ok(&["-omit-trace-statements=false", "Main.mxml"])
            .compiler
            .omit_trace_value(),
        Some(false)
    );
    assert_eq!(
        parse_ok(&["-omit-trace-statements", "Main.mxml"])
            .compiler
            .omit_trace_value(),
        Some(true)
    );
    // Both spellings together reject (single-set, Java
    // `IllegalMultipleSet`); formerly the prefix-less alias won.
    assert!(
        MxmlcArgs::parse_compat(&argv(&[
            "--compiler.omit-trace-statements=true",
            "--omit-trace-statements=false",
            "Main.mxml",
        ]))
        .is_err()
    );
}
