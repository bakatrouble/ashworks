//! `line-comment-position` (FLEX-21 follow-up 6): the
//! string-enum rule over the trivia comment layer —
//! `above` flags trailing comments, `beside` flags
//! own-line comments (Royale token-visitor semantics,
//! file-leading comments included). Also covers the
//! enum-config plumbing: config values (incl. malformed
//! and boolean-shorthand), CLI `name=value` / bare-name
//! forms, and enabled-set sync.

use flex_sdk_cli::asformat::lint_cli::run_with_stdin_in_dir;
use flex_sdk_cli::asformat::{Diagnostic, LineCommentPosition, LintOptions, RuleId, lint_source};
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn lint_pos(src: &str, position: LineCommentPosition) -> Vec<Diagnostic> {
    let opts = LintOptions::only(&[]).with_enum_rule(RuleId::LineCommentPosition, position);
    lint_source(src, &opts).unwrap()
}

fn lint_default(src: &str) -> Vec<Diagnostic> {
    lint_source(src, &LintOptions::default()).unwrap()
}

fn the_only(src: &str, position: LineCommentPosition) -> Diagnostic {
    let diags = lint_pos(src, position);
    assert_eq!(diags.len(), 1, "{src:?} ({position:?}): {diags:?}");
    diags.into_iter().next().unwrap()
}

fn assert_none(src: &str, position: LineCommentPosition) {
    let diags = lint_pos(src, position);
    assert!(diags.is_empty(), "{src:?} ({position:?}): {diags:?}");
}

const TRAILING: &str = "var x:int; // trailing\n";
const OWN_LINE: &str = "// own line\nvar x:int;\n";

#[test]
fn above_mode_flags_trailing_comments() {
    let diag = the_only(TRAILING, LineCommentPosition::Above);
    assert_eq!((diag.line, diag.column), (1, 12));
    assert_eq!(diag.message, "Comment must be above code");
    // Own-line comments pass, including a file-leading
    // header comment (no previous significant token).
    assert_none(OWN_LINE, LineCommentPosition::Above);
    // Block comments never count (Royale visits
    // single-line comment tokens only), beside or above.
    assert_none("var x:int; /* block */\n", LineCommentPosition::Above);
    assert_none("/* block */\nvar x:int;\n", LineCommentPosition::Above);
    // A comment after code on a later line is own-line.
    assert_none(
        "var x:int;\n// own line\ny = 2;\n",
        LineCommentPosition::Above,
    );
}

#[test]
fn beside_mode_flags_own_line_comments() {
    let diag = the_only(OWN_LINE, LineCommentPosition::Beside);
    assert_eq!((diag.line, diag.column), (1, 1));
    assert_eq!(diag.message, "Comment must be beside code");
    // No header exemption in Royale: a file-leading
    // comment has no previous token, so beside flags it.
    let diag = the_only("// header\nvar x:int;\n", LineCommentPosition::Beside);
    assert_eq!((diag.line, diag.column), (1, 1));
    // Trailing comments pass beside; block comments pass.
    assert_none(TRAILING, LineCommentPosition::Beside);
    assert_none("/* block */\nvar x:int;\n", LineCommentPosition::Beside);
    assert_none("var x:int; /* block */\n", LineCommentPosition::Beside);
    // Two own-line comments: two findings (one per token).
    assert_eq!(
        lint_pos("// one\n// two\nvar x:int;\n", LineCommentPosition::Beside).len(),
        2
    );
    // String contents that look like comments are not
    // comments (trivia gaps only).
    assert_none("var s:string = \"// x\";\n", LineCommentPosition::Beside);
}

#[test]
fn enum_option_syncs_enabled_set_and_defaults() {
    let rule = RuleId::LineCommentPosition;
    // Royale rule-field default is ABOVE (bool-true/bare).
    assert_eq!(
        LintOptions::default_enum_value(rule),
        Some(LineCommentPosition::Above)
    );
    assert_eq!(LintOptions::default_enum_value(RuleId::NoTrace), None);
    // with_enum_rule enables; enum_value round-trips.
    let opts = LintOptions::only(&[]).with_enum_rule(rule, LineCommentPosition::Beside);
    assert!(opts.is_enabled(rule));
    assert_eq!(opts.enum_value(rule), Some(LineCommentPosition::Beside));
    // Clearing disables and drops the value.
    let opts = opts.without(rule);
    assert!(!opts.is_enabled(rule));
    let mut opts = LintOptions::only(&[rule]).with_enum_rule(rule, LineCommentPosition::Above);
    opts.set_enum_rule(rule, None);
    assert!(!opts.is_enabled(rule));
    assert_eq!(opts.enum_value(rule), None);
    // Off by default; suppression silences a finding.
    assert!(lint_default(TRAILING).is_empty());
    assert!(lint_default(OWN_LINE).is_empty());
    assert_none(
        "// @linter:off\nvar x:int; // trailing\n",
        LineCommentPosition::Above,
    );
    // Spelling parse is case-insensitive (Royale uppercases).
    assert_eq!(
        LineCommentPosition::from_name("ABOVE"),
        Some(LineCommentPosition::Above)
    );
    assert_eq!(
        LineCommentPosition::from_name("Beside"),
        Some(LineCommentPosition::Beside)
    );
    assert_eq!(LineCommentPosition::from_name("near"), None);
}

fn run(dir: &Path, args: &[&str], stdin: &str) -> (ExitCode, String, String) {
    let mut input = Cursor::new(stdin.as_bytes().to_vec());
    let mut out: Vec<u8> = Vec::new();
    let mut err: Vec<u8> = Vec::new();
    let cli_args: Vec<String> = args.iter().map(|s| (*s).to_string()).collect();
    let code = run_with_stdin_in_dir(&cli_args, &mut input, &mut out, &mut err, dir);
    (
        code,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

fn scratch_dir() -> PathBuf {
    let dir: PathBuf =
        std::env::temp_dir().join(format!("aslint-enum-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write_cfg(dir: &Path, name: &str, text: &str) -> String {
    let path = dir.join(name);
    std::fs::write(&path, text).unwrap();
    path.display().to_string()
}

fn cfg_elem(value: &str) -> String {
    format!(
        "<aslint-config><line-comment-position>{value}</line-comment-position></aslint-config>\n"
    )
}

#[test]
fn enum_config_values() {
    let dir = scratch_dir();
    // Off by default.
    let (code, out, err) = run(&dir, &["-"], TRAILING);
    assert_eq!(code, ExitCode::from(0), "{err}");
    assert_eq!(out, "");
    // Config enum value enables beside mode.
    let cfg = write_cfg(&dir, "beside.xml", &cfg_elem("beside"));
    let (code, out, err) = run(&dir, &["--load-config", &cfg, "-"], OWN_LINE);
    assert_eq!(code, ExitCode::from(1), "{err}");
    assert!(out.contains("line-comment-position"), "{out}");
    assert!(out.contains("beside code"), "{out}");
    // Case-insensitive spelling in config.
    let cfg = write_cfg(&dir, "Above.xml", &cfg_elem("Above"));
    let (code, out, _) = run(&dir, &["--load-config", &cfg, "-"], TRAILING);
    assert_eq!(code, ExitCode::from(1), "{out}");
    assert!(out.contains("above code"), "{out}");
    // Boolean true takes the rule-field default (above).
    let cfg = write_cfg(&dir, "true.xml", &cfg_elem("true"));
    let (code, out, _) = run(&dir, &["--load-config", &cfg, "-"], TRAILING);
    assert_eq!(code, ExitCode::from(1), "{out}");
    let (code, out, _) = run(&dir, &["--load-config", &cfg, "-"], OWN_LINE);
    assert_eq!(code, ExitCode::from(0), "{out}");
    // Malformed enum value is fatal (exit 2).
    let cfg = write_cfg(&dir, "bad.xml", &cfg_elem("near"));
    let (code, out, err) = run(&dir, &["--load-config", &cfg, "-"], TRAILING);
    assert_eq!(code, ExitCode::from(2), "{out} {err}");
    assert!(
        err.contains("invalid value 'near' for 'line-comment-position'"),
        "{err}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn enum_cli_values() {
    let dir = scratch_dir();
    // CLI: name=value, bare name (default above), malformed
    // fatal, and --disable wins over config.
    let (code, out, err) = run(
        &dir,
        &["--enable", "line-comment-position=beside", "-"],
        OWN_LINE,
    );
    assert_eq!(code, ExitCode::from(1), "{err} {out}");
    let (code, out, _) = run(&dir, &["--enable", "line-comment-position", "-"], TRAILING);
    assert_eq!(code, ExitCode::from(1), "{out}");
    assert!(out.contains("above code"), "{out}");
    let (code, _, err) = run(
        &dir,
        &["--enable", "line-comment-position=near", "-"],
        TRAILING,
    );
    assert_eq!(code, ExitCode::from(2), "{err}");
    assert!(err.contains("line-comment-position=near"), "{err}");
    let cfg = write_cfg(&dir, "beside.xml", &cfg_elem("beside"));
    let (code, out, _) = run(
        &dir,
        &[
            "--load-config",
            &cfg,
            "--disable",
            "line-comment-position",
            "-",
        ],
        OWN_LINE,
    );
    assert_eq!(code, ExitCode::from(0), "{out}");
    let _ = std::fs::remove_dir_all(&dir);
}
