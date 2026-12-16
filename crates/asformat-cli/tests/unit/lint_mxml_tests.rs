//! MXML tag rules (FLEX-21 follow-up 7): `mxml-empty-attr`
//! and `mxml-id` over the roxmltree DOM — raw-value
//! semantics (entity spellings), exact positions,
//! namespace-declaration separation, no suppression for
//! tag rules (Royale `MXMLLinter` evidence), malformed
//! XML refusal, and CLI routing.

use asformat_cli::lint_cli::run_with_stdin_in_dir;
use asformat_cli::{Diagnostic, LintOptions, RuleId, lint_mxml_source};
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn lint_mxml(src: &str, rules: &[RuleId]) -> Vec<Diagnostic> {
    lint_mxml_source(src, &LintOptions::only(rules)).unwrap()
}

fn the_only(src: &str, rule: RuleId) -> Diagnostic {
    let diags = lint_mxml(src, &[rule]);
    assert_eq!(diags.len(), 1, "{src:?} ({rule:?}): {diags:?}");
    diags.into_iter().next().unwrap()
}

fn assert_none(src: &str, rule: RuleId) {
    let diags = lint_mxml(src, &[rule]);
    assert!(diags.is_empty(), "{src:?} ({rule:?}): {diags:?}");
}

#[test]
fn empty_attr_raw_value_semantics() {
    let rule = RuleId::MxmlEmptyAttr;
    let diag = the_only("<s:Application xmlns:s=\"urn:s\" width=\"\"/>\n", rule);
    assert_eq!((diag.line, diag.column), (1, 32));
    assert_eq!(diag.message, "MXML attribute 'width' value is empty");
    // Whitespace-only raw values trim empty (Java trim).
    assert_eq!(
        lint_mxml("<s:Application xmlns:s=\"urn:s\" width=\"  \"/>\n", &[rule]).len(),
        1
    );
    assert_eq!(
        lint_mxml("<s:Application xmlns:s=\"urn:s\" width='\t'/>\n", &[rule]).len(),
        1
    );
    // Entity spellings are raw text, not decoded: `&#x20;`
    // and `&#160;` are non-empty raw values (Royale passes).
    assert_none(
        "<s:Application xmlns:s=\"urn:s\" width=\"&#x20;\"/>\n",
        rule,
    );
    assert_none(
        "<s:Application xmlns:s=\"urn:s\" width=\"&#160;\"/>\n",
        rule,
    );
    assert_none("<s:Application xmlns:s=\"urn:s\" width=\"100%\"/>\n", rule);
    // Namespace declarations never reach the check
    // (roxmltree separates them; pinned conservative).
    assert_none(
        "<s:Application xmlns:s=\"urn:s\" xmlns:fx=\"http://example.com/fx\"/>\n",
        rule,
    );
    // Nested elements are visited; positions are exact.
    let src = "<s:Application xmlns:s=\"urn:s\">\n  <s:Label text=\"\"/>\n</s:Application>\n";
    let diag = the_only(src, rule);
    assert_eq!((diag.line, diag.column), (2, 12));
    // Default-off guard.
    let diags = lint_mxml_source(
        "<s:Application xmlns:s=\"urn:s\" width=\"\"/>\n",
        &LintOptions::default(),
    )
    .unwrap();
    assert!(diags.is_empty());
    // Pinned Royale behavior: MXMLLinter runs tag visitors
    // outside the @linter:off token loop — directives do
    // not suppress these rules.
    assert_eq!(
        lint_mxml(
            "<!-- @linter:off -->\n<s:Application xmlns:s=\"urn:s\" width=\"\"/>\n",
            &[rule]
        )
        .len(),
        1
    );
}

#[test]
fn mxml_id_pattern_not_duplicates() {
    let rule = RuleId::MxmlId;
    let diag = the_only("<s:Application xmlns:s=\"urn:s\" id=\"Bad\"/>\n", rule);
    assert_eq!((diag.line, diag.column), (1, 32));
    assert_eq!(
        diag.message,
        "MXML id 'Bad' does not match the pattern '^[a-z][a-zA-Z0-9]*$'"
    );
    for bad in ["_id", "1id", "my-id", "my id"] {
        let src = format!("<s:Application xmlns:s=\"urn:s\" id=\"{bad}\"/>\n");
        assert_eq!(lint_mxml(&src, &[rule]).len(), 1, "{bad}");
    }
    // Raw value decides: an entity spelling fails the
    // pattern even though it decodes to a letter.
    let diag = the_only("<s:Application xmlns:s=\"urn:s\" id=\"&#65;\"/>\n", rule);
    assert!(diag.message.contains("'&#65;'"), "{}", diag.message);
    // Valid ids pass — including duplicates (this is a
    // pattern rule, not a uniqueness check).
    assert_none("<s:Application xmlns:s=\"urn:s\" id=\"myId1\"/>\n", rule);
    assert_none(
        "<s:Application xmlns:s=\"urn:s\">\n<s:Label id=\"same\"/>\n<s:Button id=\"same\"/>\n</s:Application>\n",
        rule,
    );
    // Qualified ids are out of scope (pinned conservative:
    // only the unqualified `id` attribute is checked).
    assert_none(
        "<s:Application xmlns:s=\"urn:s\" xmlns:fx=\"http://example.com/fx\" fx:id=\"Bad\"/>\n",
        rule,
    );
    // An empty id fails both rules independently.
    let src = "<s:Application xmlns:s=\"urn:s\" id=\"\"/>\n";
    assert_eq!(lint_mxml(src, &[RuleId::MxmlEmptyAttr]).len(), 1);
    assert_eq!(lint_mxml(src, &[RuleId::MxmlId]).len(), 1);
    assert_eq!(
        lint_mxml(src, &[RuleId::MxmlEmptyAttr, RuleId::MxmlId]).len(),
        2
    );
    // Default-off guard.
    let diags = lint_mxml_source(
        "<s:Application xmlns:s=\"urn:s\" id=\"Bad\"/>\n",
        &LintOptions::default(),
    )
    .unwrap();
    assert!(diags.is_empty());
}

#[test]
fn malformed_xml_refuses_without_partial_findings() {
    let opts = LintOptions::only(&[RuleId::MxmlEmptyAttr, RuleId::MxmlId]);
    let err =
        lint_mxml_source("<s:Application xmlns:s=\"urn:s\" width=\"\">\n", &opts).unwrap_err();
    assert!(err.message.contains("XML parse refused"), "{}", err.message);
    assert!(err.line >= 1 && err.column >= 1, "{err:?}");
    let err = lint_mxml_source("not xml at all\n", &opts).unwrap_err();
    assert!(err.message.contains("XML parse refused"), "{}", err.message);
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

#[test]
fn mxml_cli_and_config_routing() {
    let dir: PathBuf =
        std::env::temp_dir().join(format!("aslint-mxml-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mxml = dir.join("App.mxml");
    std::fs::write(
        &mxml,
        "<s:Application xmlns:s=\"urn:s\" id=\"Bad\" width=\"\"/>\n",
    )
    .unwrap();
    let mxml_s = mxml.display().to_string();
    // Default-off: clean exit 0.
    let (code, out, err) = run(&dir, &[&mxml_s], "");
    assert_eq!(code, ExitCode::from(0), "{err}");
    assert_eq!(out, "");
    // CLI enables each rule on an explicit .mxml path.
    let (code, out, _) = run(&dir, &["--enable", "mxml-id", &mxml_s], "");
    assert_eq!(code, ExitCode::from(1), "{out}");
    assert!(out.contains("mxml-id"), "{out}");
    let (code, out, _) = run(&dir, &["--enable", "mxml-empty-attr", &mxml_s], "");
    assert_eq!(code, ExitCode::from(1), "{out}");
    assert!(out.contains("mxml-empty-attr"), "{out}");
    // Config-file boolean enables identically.
    let cfg = dir.join("mxml.xml");
    std::fs::write(
        &cfg,
        "<aslint-config><mxml-id>true</mxml-id></aslint-config>\n",
    )
    .unwrap();
    let (code, out, _) = run(
        &dir,
        &["--load-config", &cfg.display().to_string(), &mxml_s],
        "",
    );
    assert_eq!(code, ExitCode::from(1), "{out}");
    assert!(out.contains("mxml-id"), "{out}");
    // Malformed .mxml is a parse-error diagnostic (exit 2),
    // never a partial guess.
    std::fs::write(&mxml, "<s:Application>\n").unwrap();
    let (code, out, _) = run(&dir, &["--enable", "mxml-id", &mxml_s], "");
    assert_eq!(code, ExitCode::from(2), "{out}");
    assert!(out.contains("parse-error"), "{out}");
    // Stdin stays AS mode (routing is by extension only):
    // an AS default-rule finding comes back as usual.
    let (code, out, _) = run(&dir, &["-"], "var a = 0123;\n");
    assert_eq!(code, ExitCode::from(1), "{out}");
    assert!(out.contains("no-leading-zero"), "{out}");
    let _ = std::fs::remove_dir_all(&dir);
}
