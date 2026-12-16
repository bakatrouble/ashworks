//! MXML linting (FU7 tag rules, FU9/10 Script delegation,
//! FU11 filestem class name): raw-value semantics, exact
//! positions, malformed refusal, CLI routing.

use asformat_cli::lint_cli::run_with_stdin_in_dir;
use asformat_cli::{Diagnostic, LintOptions, RuleId, lint_mxml_source, lint_mxml_source_named};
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
    // Malformed .mxml is a parse-error diagnostic (exit 2).
    std::fs::write(&mxml, "<s:Application>\n").unwrap();
    let (code, out, _) = run(&dir, &["--enable", "mxml-id", &mxml_s], "");
    assert_eq!(code, ExitCode::from(2), "{out}");
    assert!(out.contains("parse-error"), "{out}");
    // Stdin stays AS mode (routing is by extension only).
    let (code, out, _) = run(&dir, &["-"], "var a = 0123;\n");
    assert_eq!(code, ExitCode::from(1), "{out}");
    assert!(out.contains("no-leading-zero"), "{out}");
    let _ = std::fs::remove_dir_all(&dir);
}

const FX_NS: &str = "http://ns.adobe.com/mxml/2009";

fn script_doc(inner: &str) -> String {
    format!("<s:Application xmlns:s=\"urn:s\" xmlns:fx=\"{FX_NS}\">\n{inner}\n</s:Application>\n")
}

#[test]
fn script_cdata_and_plain_text_exact_positions() {
    // CDATA form: finding carries the .mxml line/column.
    let src = script_doc("<fx:Script>\n<![CDATA[\ntrace(\"x\");\n]]>\n</fx:Script>");
    let diag = the_only_as(&src, RuleId::NoTrace);
    assert_eq!((diag.line, diag.column), (4, 1));
    assert_eq!(diag.message, "Must not call trace() function");
    // Plain (unescaped) text form is also exact.
    let src = script_doc("<fx:Script>trace(\"x\");</fx:Script>");
    let diag = the_only_as(&src, RuleId::NoTrace);
    assert_eq!((diag.line, diag.column), (2, 12));
    // Entity-escaped text lints exactly (FU10).
    let src = script_doc("<fx:Script>trace(&quot;x&quot;);</fx:Script>");
    let diag = the_only_as(&src, RuleId::NoTrace);
    assert_eq!((diag.line, diag.column), (2, 12));
    // Non-MXML-namespace Script elements are ignored.
    let src = script_doc("<s:Script><![CDATA[trace(\"x\");]]></s:Script>");
    assert_none_as(&src, RuleId::NoTrace);
}

#[test]
fn script_suppression_and_malformed_block_skip() {
    // Directives inside the script are honored.
    let src = script_doc(
        "<fx:Script><![CDATA[\n// @linter:off\ntrace(\"a\");\n// @linter:on\ntrace(\"b\");\n]]></fx:Script>",
    );
    let diags = lint_mxml(&src, &[RuleId::NoTrace]);
    assert_eq!(diags.len(), 1, "{diags:?}");
    assert_eq!(diags[0].line, 6);
    // A parse-failing block is skipped; siblings lint.
    let src = script_doc(
        "<fx:Script><![CDATA[\nfunction broken( {\n]]></fx:Script>\n<fx:Script><![CDATA[\ntrace(\"x\");\n]]></fx:Script>",
    );
    let diags = lint_mxml(&src, &[RuleId::NoTrace]);
    assert_eq!(diags.len(), 1, "{diags:?}");
    assert_eq!(diags[0].line, 6);
}

#[test]
fn script_wrapper_context_and_rule_coexistence() {
    let src = script_doc("<fx:Script><![CDATA[\nvar Bad_Name:int;\n]]></fx:Script>");
    // Wrapper = class body: the declaration is a field.
    assert_eq!(lint_mxml(&src, &[RuleId::FieldName]).len(), 1);
    assert_none_as(&src, RuleId::LocalVarParamName);
    // missing-semicolon inside scripts, exact positions.
    let src = script_doc("<fx:Script><![CDATA[\nfoo()\nbar();\n]]></fx:Script>");
    let diag = the_only_as(&src, RuleId::MissingSemicolon);
    assert_eq!((diag.line, diag.column), (3, 6));
    // Tag + script rules coexist; defaults keep both off.
    let src = script_doc("<fx:Script><![CDATA[\ntrace(\"x\");\n]]></fx:Script>");
    let with_attr = src.replacen("<s:Application", "<s:Application width=\"\"", 1);
    let diags = lint_mxml(&with_attr, &[RuleId::MxmlEmptyAttr, RuleId::NoTrace]);
    assert_eq!(diags.len(), 2, "{diags:?}");
    assert_eq!(diags[0].line, 1);
    assert_eq!(diags[1].line, 3);
    let diags = lint_mxml_source(&with_attr, &LintOptions::default()).unwrap();
    assert!(diags.is_empty());
}

#[test]
fn escaped_entity_offset_mapping() {
    // Finding after entities on the same line maps past
    // their full source width (not the decoded width).
    let src = script_doc("<fx:Script>var s:string = &quot;a&quot;; trace(\"y\");</fx:Script>");
    let diag = the_only_as(&src, RuleId::NoTrace);
    assert_eq!((diag.line, diag.column), (2, 42));
    // Diagnostic landing exactly on an entity-decoded char
    // (the `t` of trace) reports the entity's source start.
    let src = script_doc("<fx:Script>&#116;race(\"x\");</fx:Script>");
    let diag = the_only_as(&src, RuleId::NoTrace);
    assert_eq!((diag.line, diag.column), (2, 12));
    // Multi-byte decoded char: the following diagnostic
    // maps past the entity's full source width.
    let src = script_doc("<fx:Script>trace(\"&#x1F600;\"); trace(\"y\");</fx:Script>");
    let diags = lint_mxml(&src, &[RuleId::NoTrace]);
    assert_eq!(diags.len(), 2, "{diags:?}");
    assert_eq!((diags[0].line, diags[0].column), (2, 12));
    assert_eq!((diags[1].line, diags[1].column), (2, 32));
    // Mixed CDATA + escaped text in one block compose.
    let src = script_doc("<fx:Script><![CDATA[trace(\"a\");]]>trace(&quot;b&quot;);</fx:Script>");
    let diags = lint_mxml(&src, &[RuleId::NoTrace]);
    assert_eq!(diags.len(), 2, "{diags:?}");
    assert_eq!((diags[0].line, diags[0].column), (2, 21));
    assert_eq!((diags[1].line, diags[1].column), (2, 35));
    // Invalid entities never reach the decoder: the XML
    // parse gate refuses the document wholesale.
    let src = script_doc("<fx:Script>trace(&bogus;);</fx:Script>");
    assert!(lint_mxml_source(&src, &LintOptions::only(&[RuleId::NoTrace])).is_err());
    // Escaped operators decode to AS-significant chars and
    // lint as such (Royale compilable-text semantics):
    // `a &lt; b` becomes a comparison statement tail.
    let src = script_doc("<fx:Script>var ok:Boolean = a &lt; b;\ntrace(ok);</fx:Script>");
    let diag = the_only_as(&src, RuleId::NoTrace);
    assert_eq!((diag.line, diag.column), (3, 1));
}

fn the_only_as(src: &str, rule: RuleId) -> Diagnostic {
    let diags = lint_mxml(src, &[rule]);
    assert_eq!(diags.len(), 1, "{src:?} ({rule:?}): {diags:?}");
    diags.into_iter().next().unwrap()
}

fn assert_none_as(src: &str, rule: RuleId) {
    let diags = lint_mxml(src, &[rule]);
    assert!(diags.is_empty(), "{src:?} ({rule:?}): {diags:?}");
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
