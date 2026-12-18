//! MXML Script delegation, later slices (FU11 filestem
//! class name, FU12 malformed-block reporting): ctor
//! recognition via the synthesized wrapper name and
//! per-block parse-error diagnostics at mapped positions.

use flex_sdk_cli::asformat::lint_cli::run_with_stdin_in_dir;
use flex_sdk_cli::asformat::{
    Diagnostic, LintOptions, RuleId, lint_mxml_source, lint_mxml_source_named,
};
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn lint_mxml(src: &str, rules: &[RuleId]) -> Vec<Diagnostic> {
    lint_mxml_source(src, &LintOptions::only(rules)).unwrap()
}

const FX_NS: &str = "http://ns.adobe.com/mxml/2009";

fn script_doc(inner: &str) -> String {
    format!("<s:Application xmlns:s=\"urn:s\" xmlns:fx=\"{FX_NS}\">\n{inner}\n</s:Application>\n")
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
fn malformed_block_reporting_forms() {
    // Plain-text form: parse-error at the exact .mxml spot.
    let src = script_doc("<fx:Script>function broken( {</fx:Script>");
    let diags = lint_mxml(&src, &[RuleId::NoTrace]);
    assert_eq!(diags.len(), 1, "{diags:?}");
    assert_eq!(diags[0].rule_name(), "parse-error");
    assert_eq!((diags[0].line, diags[0].column), (2, 29));
    // Escaped form: error after entities maps past their
    // full source widths (decoded col would be 41).
    let src = script_doc("<fx:Script>trace(&quot;x&quot;); function broken( {</fx:Script>");
    // The block fails as a whole: only the parse-error
    // reports (its column proves the entity-width mapping).
    let diags = lint_mxml(&src, &[RuleId::NoTrace]);
    assert_eq!(diags.len(), 1, "{diags:?}");
    assert_eq!(diags[0].rule_name(), "parse-error");
    assert_eq!((diags[0].line, diags[0].column), (2, 51));
    // Invalid filestem: synth fails in the wrapper header
    // — reported once at the block's open-tag end (FU14).
    let src = script_doc("<fx:Script><![CDATA[\ntrace(\"x\");\n]]></fx:Script>");
    let opts = LintOptions::only(&[RuleId::NoTrace]);
    let diags = lint_mxml_source_named(&src, &opts, Some("123.mxml")).unwrap();
    assert_eq!(diags.len(), 1, "{diags:?}");
    assert_eq!(diags[0].rule_name(), "parse-error");
    assert_eq!((diags[0].line, diags[0].column), (2, 12));
}

#[test]
fn malformed_block_cli_exit2_with_sibling_findings() {
    let dir: PathBuf =
        std::env::temp_dir().join(format!("aslint-malformed-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mxml = dir.join("Mixed.mxml");
    std::fs::write(
        &mxml,
        script_doc(
            "<fx:Script><![CDATA[\nfunction broken( {\n]]></fx:Script>\n<fx:Script><![CDATA[\ntrace(\"x\");\n]]></fx:Script>",
        ),
    )
    .unwrap();
    let (code, out, err) = run(
        &dir,
        &["--enable", "no-trace", &mxml.display().to_string()],
        "",
    );
    // Parse-error diagnostics are fatal (exit 2), like a
    // whole-file .as parse failure; sibling findings print.
    assert_eq!(code, ExitCode::from(2), "{err}");
    assert!(out.contains("parse-error"), "{out}");
    assert!(out.contains("no-trace"), "{out}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn filestem_ctor_recognition_named_and_fallback() {
    let ret_rule = RuleId::NoConstructorReturnType;
    let widget_ctor = script_doc(
        "<fx:Script><![CDATA[\npublic function Widget():int { return 1; }\n]]></fx:Script>",
    );
    let opts = LintOptions::only(&[ret_rule]);
    // Named by file stem: Widget() is the constructor;
    // a different stem or the fallback makes it a method.
    let diags = lint_mxml_source_named(&widget_ctor, &opts, Some("Widget.mxml")).unwrap();
    assert_eq!(diags.len(), 1, "{diags:?}");
    let diags = lint_mxml_source_named(&widget_ctor, &opts, Some("Other.mxml")).unwrap();
    assert!(diags.is_empty(), "{diags:?}");
    let diags = lint_mxml_source(&widget_ctor, &opts).unwrap();
    assert!(diags.is_empty(), "{diags:?}");
    // Stem is before the first dot (Royale indexOf).
    let my_ctor =
        script_doc("<fx:Script><![CDATA[\npublic function my():int { return 1; }\n]]></fx:Script>");
    let diags = lint_mxml_source_named(&my_ctor, &opts, Some("my.app.mxml")).unwrap();
    assert_eq!(diags.len(), 1, "{diags:?}");
    // Fallback recognizes a root-named constructor.
    let app_ctor = script_doc(
        "<fx:Script><![CDATA[\npublic function Application():int { return 1; }\n]]></fx:Script>",
    );
    assert_eq!(lint_mxml_source(&app_ctor, &opts).unwrap().len(), 1);
    let diags = lint_mxml_source_named(&app_ctor, &opts, Some("Widget.mxml")).unwrap();
    assert!(diags.is_empty(), "{diags:?}");
    // Second consumer: missing-constructor-super.
    let bare_ctor =
        script_doc("<fx:Script><![CDATA[\npublic function Widget() {}\n]]></fx:Script>");
    let super_opts = LintOptions::only(&[RuleId::MissingConstructorSuper]);
    let diags = lint_mxml_source_named(&bare_ctor, &super_opts, Some("Widget.mxml")).unwrap();
    assert_eq!(diags.len(), 1, "{diags:?}");
    let diags = lint_mxml_source(&bare_ctor, &super_opts).unwrap();
    assert!(diags.is_empty(), "{diags:?}");
    // Fallback sanitizes a hyphenated root name.
    let hyphen_root = format!(
        "<s:my-comp xmlns:s=\"urn:s\" xmlns:fx=\"{FX_NS}\">\n<fx:Script><![CDATA[\npublic function my_comp():int {{ return 1; }}\n]]></fx:Script>\n</s:my-comp>\n"
    );
    assert_eq!(lint_mxml_source(&hyphen_root, &opts).unwrap().len(), 1);
}

#[test]
fn filestem_ctor_recognition_via_cli_path() {
    let dir: PathBuf =
        std::env::temp_dir().join(format!("aslint-stem-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let widget = dir.join("Widget.mxml");
    std::fs::write(
        &widget,
        script_doc(
            "<fx:Script><![CDATA[\npublic function Widget():int { return 1; }\n]]></fx:Script>",
        ),
    )
    .unwrap();
    let (code, out, err) = run(
        &dir,
        &[
            "--enable",
            "no-constructor-return-type",
            &widget.display().to_string(),
        ],
        "",
    );
    assert_eq!(code, ExitCode::from(1), "{err}");
    assert!(out.contains("no-constructor-return-type"), "{out}");
    // Same content, different file name: no ctor.
    let other = dir.join("Other.mxml");
    std::fs::write(&other, std::fs::read_to_string(&widget).unwrap()).unwrap();
    let (code, out, _) = run(
        &dir,
        &[
            "--enable",
            "no-constructor-return-type",
            &other.display().to_string(),
        ],
        "",
    );
    assert_eq!(code, ExitCode::from(0), "{out}");
    assert_eq!(out, "");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn markup_children_are_pure_gaps() {
    // XML comment between statements: positions after the
    // gap are exact source positions.
    let src = script_doc("<fx:Script>var x:int;<!-- c -->trace(\"t\");</fx:Script>");
    let diags = lint_mxml(&src, &[RuleId::NoTrace]);
    assert_eq!(diags.len(), 1, "{diags:?}");
    assert_eq!((diags[0].line, diags[0].column), (2, 32));
    // Concatenation has NO separator (Royale appends text
    // children directly): tr + ace joins into `trace`.
    let src = script_doc("<fx:Script>tr<!--x-->ace(\"t\");</fx:Script>");
    let diags = lint_mxml(&src, &[RuleId::NoTrace]);
    assert_eq!(diags.len(), 1, "{diags:?}");
    assert_eq!((diags[0].line, diags[0].column), (2, 12));
    // Processing instruction gap.
    let src = script_doc("<fx:Script>var x:int;<?pi data?>trace(\"t\");</fx:Script>");
    let diags = lint_mxml(&src, &[RuleId::NoTrace]);
    assert_eq!(diags.len(), 1, "{diags:?}");
    assert_eq!((diags[0].line, diags[0].column), (2, 33));
}

#[test]
fn element_children_are_pure_gaps() {
    // Element child (incl. its text) is excluded wholesale;
    // surrounding text lints at true positions.
    let src = script_doc("<fx:Script>var x:int;<inner>junk</inner>trace(\"t\");</fx:Script>");
    let diags = lint_mxml(&src, &[RuleId::NoTrace]);
    assert_eq!(diags.len(), 1, "{diags:?}");
    assert_eq!((diags[0].line, diags[0].column), (2, 41));
    // Nested elements, self-closing tags, and a CDATA
    // section inside the element (its `</a>` is text).
    let src =
        script_doc("<fx:Script>var x:int;<a><b/><![CDATA[</a>]]></a>trace(\"t\");</fx:Script>");
    let diags = lint_mxml(&src, &[RuleId::NoTrace]);
    assert_eq!(diags.len(), 1, "{diags:?}");
    assert_eq!((diags[0].line, diags[0].column), (2, 49));
    // A comment inside CDATA is AS text, not markup: the
    // next line still lints.
    let src = script_doc("<fx:Script><![CDATA[<!-- c -->\ntrace(\"t\");\n]]></fx:Script>");
    let diags = lint_mxml(&src, &[RuleId::NoTrace]);
    assert_eq!(diags.len(), 1, "{diags:?}");
    assert_eq!((diags[0].line, diags[0].column), (3, 1));
    // FU12 reporting maps across a comment gap too.
    let src = script_doc("<fx:Script>var x:int;<!--c-->function broken( {</fx:Script>");
    let diags = lint_mxml(&src, &[RuleId::NoTrace]);
    assert_eq!(diags.len(), 1, "{diags:?}");
    assert_eq!(diags[0].rule_name(), "parse-error");
    assert_eq!((diags[0].line, diags[0].column), (2, 47));
}

#[test]
fn wrapper_failure_reported_once_per_file() {
    // Invalid stem + two Script blocks: exactly one
    // parse-error (Royale multiplicity is per synthesized
    // file), at the first block's open-tag end.
    let src = script_doc(
        "<fx:Script><![CDATA[\ntrace(\"a\");\n]]></fx:Script>\n<fx:Script><![CDATA[\ntrace(\"b\");\n]]></fx:Script>",
    );
    let opts = LintOptions::only(&[RuleId::NoTrace]);
    let diags = lint_mxml_source_named(&src, &opts, Some("123.mxml")).unwrap();
    assert_eq!(diags.len(), 1, "{diags:?}");
    assert_eq!(diags[0].rule_name(), "parse-error");
    assert_eq!((diags[0].line, diags[0].column), (2, 12));
    // Footer-offset failure (unclosed brace swallows the
    // synth footer): same once-per-file reporting rule.
    let src = script_doc("<fx:Script><![CDATA[\nfunction f() {\n]]></fx:Script>");
    let diags = lint_mxml(&src, &[RuleId::NoTrace]);
    assert_eq!(diags.len(), 1, "{diags:?}");
    assert_eq!(diags[0].rule_name(), "parse-error");
    assert_eq!((diags[0].line, diags[0].column), (2, 12));
}

#[test]
fn invalid_stem_cli_reports_once_exit2() {
    let dir: PathBuf =
        std::env::temp_dir().join(format!("aslint-stem123-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mxml = dir.join("123.mxml");
    std::fs::write(
        &mxml,
        script_doc("<fx:Script><![CDATA[\ntrace(\"x\");\n]]></fx:Script>"),
    )
    .unwrap();
    let (code, out, _err) = run(
        &dir,
        &["--enable", "no-trace", &mxml.display().to_string()],
        "",
    );
    assert_eq!(code, ExitCode::from(2), "{out}");
    assert_eq!(out.matches("parse-error").count(), 1, "{out}");
    assert!(!out.contains("no-trace"), "{out}");
    let _ = std::fs::remove_dir_all(&dir);
}
