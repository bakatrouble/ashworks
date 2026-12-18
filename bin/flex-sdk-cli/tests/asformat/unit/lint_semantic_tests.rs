//! Semantic-shape rules (FLEX-21 follow-up 5):
//! `local-var-param-name`, `local-var-shadows-field`,
//! `no-string-event`, `no-this-closure`,
//! `no-constructor-dispatch`. Per rule: positive case with
//! exact line/column/message, Royale exclusion negatives
//! (including the pinned doubt cases), default-off guard,
//! and suppression. Plus config/CLI enable checks.

use flex_sdk_cli::asformat::lint_cli::run_with_stdin_in_dir;
use flex_sdk_cli::asformat::{Diagnostic, LintOptions, RuleId, lint_source};
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn lint_only(src: &str, rule: RuleId) -> Vec<Diagnostic> {
    lint_source(src, &LintOptions::only(&[rule])).unwrap()
}

fn lint_default(src: &str) -> Vec<Diagnostic> {
    lint_source(src, &LintOptions::default()).unwrap()
}

fn the_only(src: &str, rule: RuleId) -> Diagnostic {
    let diags = lint_only(src, rule);
    assert_eq!(diags.len(), 1, "{src:?} ({rule:?}): {diags:?}");
    diags.into_iter().next().unwrap()
}

fn assert_none(src: &str, rule: RuleId) {
    let diags = lint_only(src, rule);
    assert!(diags.is_empty(), "{src:?} ({rule:?}): {diags:?}");
}

fn at(diag: &Diagnostic, line: u32, column: u32) {
    assert_eq!(
        (diag.line, diag.column),
        (line, column),
        "wrong position for {}: {diag:?}",
        diag.rule_name()
    );
}

#[test]
fn local_var_param_name_pattern() {
    let rule = RuleId::LocalVarParamName;
    let pattern = "^[a-z][a-zA-Z0-9]*$";
    // Parameter side (Royale ArgumentID visitor): bad names
    // fire at the name; message carries name + pattern.
    let diag = the_only("function f(_x:int):void {}\n", rule);
    at(&diag, 1, 12);
    assert_eq!(
        diag.message,
        format!("Parameter name '_x' does not match the pattern '{pattern}'")
    );
    assert_eq!(lint_only("function f(X:int):void {}\n", rule).len(), 1);
    assert_eq!(
        lint_only("function f(x:int,..._r):void {}\n", rule).len(),
        1,
        "rest parameter counts"
    );
    // Closure parameters count too (no scope gate in Royale).
    let diag = the_only("var g = function(_x:int):void {};\n", rule);
    at(&diag, 1, 18);
    // Interface-signature parameters count.
    assert_eq!(
        lint_only("interface I { function m(_x:int):void; }\n", rule).len(),
        1
    );
    // Local side: non-const locals (incl. for-init vars).
    let diag = the_only("function f():void { var _y:int; }\n", rule);
    at(&diag, 1, 25);
    assert_eq!(
        diag.message,
        format!("Variable name '_y' does not match the pattern '{pattern}'")
    );
    assert_eq!(
        lint_only(
            "function f():void { for (var _i:int = 0; _i < 1; _i++) {} }\n",
            rule
        )
        .len(),
        1
    );
    // Exclusions: const locals, fields, package variables —
    // Royale's containing-scope test skips type/package.
    assert_none("function f():void { const _Y:int = 1; }\n", rule);
    assert_none(
        "package p { public class C { private var _x:int; } }\n",
        rule,
    );
    assert_none("package p { var _x:int; }\n", rule);
    // Pinned doubt: catch parameters never fire (Royale node
    // kind undecided; stay conservative).
    assert_none("function f():void { try {} catch (_e:Error) {} }\n", rule);
    // Good names are clean; default-off; suppression.
    assert_none(
        "function f(x:int,y2:int,...rest):void { var z:int; }\n",
        rule,
    );
    assert!(lint_default("function f(_x:int):void { var _y:int; }\n").is_empty());
    assert_none("// @linter:off\nfunction f(_x:int):void {}\n", rule);
}

#[test]
fn local_var_shadows_field_scope() {
    let rule = RuleId::LocalVarShadowsField;
    let src = "package p {\npublic class C {\nprivate var count:int;\npublic function m():void {\nvar count:int;\n}\n}\n}\n";
    let diag = the_only(src, rule);
    at(&diag, 5, 5);
    assert_eq!(
        diag.message,
        "Local variable 'count' has the same name as field in class 'C'"
    );
    // Const locals shadow too (Royale has no const exclusion
    // here), as do for-init vars and locals in closures.
    assert_eq!(
        lint_only(
            "package p {\npublic class C {\nprivate var count:int;\npublic function m():void { const count:int = 1; }\n}\n}\n",
            rule
        )
        .len(),
        1
    );
    assert_eq!(
        lint_only(
            "package p {\npublic class C {\nprivate var count:int;\npublic function m():void { for (var count:int = 0; count < 1; count++) {} }\n}\n}\n",
            rule
        )
        .len(),
        1
    );
    assert_eq!(
        lint_only(
            "package p {\npublic class C {\nprivate var count:int;\npublic function m():void { var g = function():void { var count:int; }; }\n}\n}\n",
            rule
        )
        .len(),
        1
    );
    // Clean: different name; a field of an unrelated class;
    // a superclass-only field (Royale scans direct class
    // scope only); a package variable outside any class.
    assert_none(
        "package p {\npublic class C {\nprivate var count:int;\npublic function m():void { var other:int; }\n}\n}\n",
        rule,
    );
    assert_none(
        "package p {\npublic class A { private var count:int; }\npublic class B {\npublic function m():void { var count:int; }\n}\n}\n",
        rule,
    );
    assert_none(
        "package p {\npublic class A { protected var count:int; }\npublic class B extends A {\npublic function m():void { var count:int; }\n}\n}\n",
        rule,
    );
    assert_none(
        "package p {\nvar count:int;\npublic class C { private var count:int; }\n}\n",
        rule,
    );
    assert!(lint_default(src).is_empty());
    assert_none(&format!("// @linter:off\n{src}"), rule);
}

#[test]
fn no_string_event_listener_calls() {
    let rule = RuleId::NoStringEvent;
    let diag = the_only(
        "function f():void { addEventListener(\"click\", h); }\n",
        rule,
    );
    at(&diag, 1, 38);
    assert_eq!(
        diag.message,
        "Calls to 'addEventListener' must use constant value instead of string literal for event name"
    );
    let diag = the_only(
        "function f():void { this.removeEventListener(\"click\", h); }\n",
        rule,
    );
    at(&diag, 1, 46);
    assert!(
        diag.message.contains("'removeEventListener'"),
        "{}",
        diag.message
    );
    assert_eq!(
        lint_only(
            "function f():void { obj.hasEventListener(\"click\"); }\n",
            rule
        )
        .len(),
        1
    );
    // Exclusions: dispatchEvent is not in Royale's list;
    // identifier/constant, concatenated, parenthesized
    // (pinned doubt), and non-string first arguments pass.
    assert_none("function f():void { dispatchEvent(\"click\"); }\n", rule);
    assert_none("function f():void { addEventListener(CLICK, h); }\n", rule);
    assert_none(
        "function f():void { addEventListener(\"cli\" + \"ck\", h); }\n",
        rule,
    );
    assert_none(
        "function f():void { addEventListener((\"click\"), h); }\n",
        rule,
    );
    assert_none("function f():void { addEventListener(3, h); }\n", rule);
    assert_none(
        "function f():void { obj[\"addEventListener\"](\"click\", h); }\n",
        rule,
    );
    assert!(lint_default("function f():void { addEventListener(\"click\", h); }\n").is_empty());
    assert_none(
        "// @linter:off\nfunction f():void { addEventListener(\"click\", h); }\n",
        rule,
    );
}

#[test]
fn no_this_in_closure_token_scan() {
    let rule = RuleId::NoThisClosure;
    let diag = the_only(
        "function f():void { var g = function():void { this.x(); }; }\n",
        rule,
    );
    at(&diag, 1, 47);
    assert_eq!(diag.message, "Closure must not contain 'this' keyword");
    // One finding per `this` token in the closure body.
    assert_eq!(
        lint_only(
            "function f():void { var g = function():void { this.x(); this.y(); }; }\n",
            rule
        )
        .len(),
        2
    );
    // A nested named function statement is also a closure
    // for this rule (ancestor-function test).
    assert_eq!(
        lint_only(
            "function f():void { function g():void { this.x(); } }\n",
            rule
        )
        .len(),
        1
    );
    // Depth 3: Royale's per-function token-range scan
    // reports the innermost `this` once per enclosing
    // closure level containing it (duplicate findings).
    let diags = lint_only(
        "function f():void { var g = function():void { var h = function():void { this.x(); }; }; }\n",
        rule,
    );
    assert_eq!(diags.len(), 2, "{diags:?}");
    assert_eq!(
        (diags[0].line, diags[0].column),
        (diags[1].line, diags[1].column)
    );
    // Clean: direct method use; top-level (non-nested)
    // closure; `this` in a nested closure's parameter
    // default (outside its body braces); string text.
    assert_none("function f():void { this.x(); }\n", rule);
    assert_none("var g = function():void { this.x(); };\n", rule);
    assert_none(
        "function f():void { var g = function(a:int = this.x):void {}; }\n",
        rule,
    );
    assert_none(
        "function f():void { var g = function():void { var s:string = \"this\"; }; }\n",
        rule,
    );
    assert!(
        lint_default("function f():void { var g = function():void { this.x(); }; }\n").is_empty()
    );
    assert_none(
        "// @linter:off\nfunction f():void { var g = function():void { this.x(); }; }\n",
        rule,
    );
}

#[test]
fn no_constructor_dispatch_event_calls() {
    let rule = RuleId::NoConstructorDispatch;
    let wrap = |body: &str| {
        format!("package p {{\npublic class C {{\npublic function C() {{\n{body}\n}}\n}}\n}}\n")
    };
    let diag = the_only(&wrap("dispatchEvent(e);"), rule);
    at(&diag, 4, 1);
    assert_eq!(
        diag.message,
        "Constructor 'C' must not call 'dispatchEvent'"
    );
    let diag = the_only(&wrap("this.dispatchEvent(e);"), rule);
    at(&diag, 4, 6);
    let diag = the_only(&wrap("super.dispatchEvent(e);"), rule);
    at(&diag, 4, 7);
    // Exclusions: other receivers; non-constructor methods;
    // closures and nested functions inside the constructor
    // (nearest enclosing function wins, as in Royale).
    assert_none(&wrap("foo.dispatchEvent(e);"), rule);
    assert_none(
        "package p {\npublic class C {\npublic function m():void {\ndispatchEvent(e);\n}\n}\n}\n",
        rule,
    );
    assert_none(
        &wrap("var g = function():void { dispatchEvent(e); };"),
        rule,
    );
    assert_none(&wrap("function g():void { dispatchEvent(e); }"), rule);
    assert!(lint_default(&wrap("dispatchEvent(e);")).is_empty());
    assert_none(
        &format!("// @linter:off\n{}", wrap("dispatchEvent(e);")),
        rule,
    );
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
fn semantic_rules_config_and_cli_enable() {
    let dir: PathBuf = std::env::temp_dir().join(format!("aslint-sem-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let src = "function f():void { addEventListener(\"click\", h); }\n";
    // Off by default.
    let (code, out, err) = run(&dir, &["-"], src);
    assert_eq!(code, ExitCode::from(0), "{err}");
    assert_eq!(out, "");
    // Config-file boolean enables it.
    let cfg = dir.join("sem.xml");
    std::fs::write(
        &cfg,
        "<aslint-config><no-string-event>true</no-string-event></aslint-config>\n",
    )
    .unwrap();
    let (code, out, err) = run(
        &dir,
        &["--load-config", &cfg.display().to_string(), "-"],
        src,
    );
    assert_eq!(code, ExitCode::from(1), "{err}");
    assert!(out.contains("no-string-event"), "{out}");
    // CLI --enable works per rule; --disable wins over it.
    let (code, out, _) = run(&dir, &["--enable", "no-string-event", "-"], src);
    assert_eq!(code, ExitCode::from(1), "{out}");
    let (code, out, _) = run(
        &dir,
        &[
            "--enable",
            "no-string-event",
            "--disable",
            "no-string-event",
            "-",
        ],
        src,
    );
    assert_eq!(code, ExitCode::from(0), "{out}");
    // The other four enable by name without error.
    for name in [
        "local-var-param-name",
        "local-var-shadows-field",
        "no-this-closure",
        "no-constructor-dispatch",
    ] {
        let (code, _, err) = run(&dir, &["--enable", name, "-"], "function f():void {}\n");
        assert_eq!(code, ExitCode::from(0), "{name}: {err}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
