//! Integer-config rules (FLEX-21 follow-up 4): `max-params`
//! and `max-block-depth` — boundary counts, rest-param
//! counting, Royale's last-child depth resolution (incl.
//! its single conditional unwrap and try/finally quirk),
//! closure exclusion, config-file integer values (valid,
//! boolean-shorthand, malformed), and CLI `--enable name=N`.

use flex_sdk_cli::asformat::lint_cli::run_with_stdin_in_dir;
use flex_sdk_cli::asformat::{Diagnostic, LintOptions, RuleId, lint_source};
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn lint_with_int(src: &str, rule: RuleId, value: u32) -> Vec<Diagnostic> {
    let opts = LintOptions::only(&[]).with_int_rule(rule, value);
    lint_source(src, &opts).unwrap()
}

fn lint_default(src: &str) -> Vec<Diagnostic> {
    lint_source(src, &LintOptions::default()).unwrap()
}

fn the_only_int(src: &str, rule: RuleId, value: u32) -> Diagnostic {
    let diags = lint_with_int(src, rule, value);
    assert_eq!(diags.len(), 1, "{src:?} ({rule:?}={value}): {diags:?}");
    diags.into_iter().next().unwrap()
}

fn assert_none_int(src: &str, rule: RuleId, value: u32) {
    let diags = lint_with_int(src, rule, value);
    assert!(diags.is_empty(), "{src:?} ({rule:?}={value}): {diags:?}");
}

fn at(diag: &Diagnostic, line: u32, column: u32) {
    assert_eq!(
        (diag.line, diag.column),
        (line, column),
        "wrong position for {}: {diag:?}",
        diag.rule_name()
    );
}

const SEVEN: &str = "function f(a:int,b:int,c:int,d:int,e:int,f:int,g:int):void {}\n";
const SIX: &str = "function f(a:int,b:int,c:int,d:int,e:int,f:int):void {}\n";

#[test]
fn max_params_boundary_and_rest_counting() {
    // At the Royale rule-field default (6): six clean, seven fires
    // at the parameter-list container.
    assert_none_int(SIX, RuleId::MaxParams, 6);
    let diag = the_only_int(SEVEN, RuleId::MaxParams, 6);
    at(&diag, 1, 11);
    assert_eq!(
        diag.message,
        "Function 'f' has 7 parameters, but expected no more than 6 parameters"
    );
    // A rest parameter counts as one parameter node.
    assert_none_int(
        "function f(a:int,b:int,c:int,d:int,e:int,...r):void {}\n",
        RuleId::MaxParams,
        6,
    );
    let diag = the_only_int(
        "function f(a:int,b:int,c:int,d:int,e:int,f:int,...r):void {}\n",
        RuleId::MaxParams,
        6,
    );
    assert!(
        diag.message.contains("has 7 parameters"),
        "{}",
        diag.message
    );
    // Custom threshold; methods count too (definitions).
    assert_none_int("function f(a:int,b:int):void {}\n", RuleId::MaxParams, 2);
    assert_eq!(
        lint_with_int(
            "package p {\npublic class C {\npublic function f(a:int,b:int,c:int):void {}\n}\n}\n",
            RuleId::MaxParams,
            2
        )
        .len(),
        1
    );
    // Closures are function objects, not FunctionID nodes.
    assert_none_int(
        "var g = function(a:int,b:int,c:int,d:int,e:int,f:int,g:int):void {};\n",
        RuleId::MaxParams,
        6,
    );
    // Off by default (no threshold configured).
    assert!(lint_default(SEVEN).is_empty());
    // Suppression silences it.
    assert_none_int(
        "// @linter:off\nfunction f(a:int,b:int,c:int):void {}\n",
        RuleId::MaxParams,
        2,
    );
}

#[test]
fn max_block_depth_last_child_resolution() {
    // Depth 1 (one nested block) at threshold 1: silent.
    assert_none_int(
        "function f():void { if (x) {} }\n",
        RuleId::MaxBlockDepth,
        1,
    );
    // Depth 2 fires once per function, at the parameter list.
    let diag = the_only_int(
        "function f():void { if (x) { if (y) {} } }\n",
        RuleId::MaxBlockDepth,
        1,
    );
    at(&diag, 1, 11);
    assert_eq!(
        diag.message,
        "Function 'f' has blocks nested 2 levels deep, but expected no deeper than 1 levels"
    );
    // Bare blocks count level by level.
    assert_eq!(
        lint_with_int("function f():void { { {} } }\n", RuleId::MaxBlockDepth, 1).len(),
        1
    );
    // Else-if chains resolve through the conditional's last
    // child: the else-if's then-block holds the inner if, so
    // depth is 2 (single unwrap, as in Royale).
    assert_eq!(
        lint_with_int(
            "function f():void { if (a) {} else if (b) { if (c) {} } }\n",
            RuleId::MaxBlockDepth,
            1
        )
        .len(),
        1
    );
    // Braceless bodies do not count: if->while->block resolves
    // to the while node (not a block, not the single unwrap).
    assert_none_int(
        "function f():void { if (x) while (y) {} }\n",
        RuleId::MaxBlockDepth,
        0,
    );
    // Try without finally resolves to its last catch clause —
    // never a block — so even deep try bodies count 0 (Royale
    // quirk, mirrored); with finally, its block counts.
    assert_none_int(
        "function f():void { try { if (x) { if (y) {} } } catch (e:Error) {} }\n",
        RuleId::MaxBlockDepth,
        0,
    );
    assert_eq!(
        lint_with_int(
            "function f():void { try {} catch (e:Error) {} finally { if (x) {} } }\n",
            RuleId::MaxBlockDepth,
            1
        )
        .len(),
        1
    );
    // Switch body block counts one level plus case-tail blocks.
    assert_eq!(
        lint_with_int(
            "function f():void { switch (x) { case 1: if (y) {} } }\n",
            RuleId::MaxBlockDepth,
            1
        )
        .len(),
        1
    );
    // Nested closures do not count toward the outer function's
    // depth, and closures themselves are not checked.
    assert_none_int(
        "function f():void { var g = function():void { if (a) { if (b) {} } }; }\n",
        RuleId::MaxBlockDepth,
        1,
    );
    assert!(lint_default("function f():void { if (x) { if (y) {} } }\n").is_empty());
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

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("aslint-int-test-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write(dir: &Path, name: &str, text: &str) -> String {
    let path = dir.join(name);
    std::fs::write(&path, text).unwrap();
    path.display().to_string()
}

#[test]
fn integer_config_and_cli_values() {
    let dir = scratch("values");
    let three = "function f(a:int,b:int,c:int):void {}\n";
    // Off by default.
    let (code, out, err) = run(&dir, &["-"], SEVEN);
    assert_eq!(code, ExitCode::from(0), "{err}");
    assert_eq!(out, "");
    // Config-file integer enables with that threshold.
    let cfg = write(
        &dir,
        "max.xml",
        "<aslint-config><max-params>2</max-params></aslint-config>\n",
    );
    let (code, out, err) = run(&dir, &["--load-config", &cfg, "-"], three);
    assert_eq!(code, ExitCode::from(1), "{err}");
    assert!(out.contains("max-params"), "{out}");
    // Boolean true for an integer rule takes the Royale
    // rule-field default (6): seven params fire, three do not.
    let cfg = write(
        &dir,
        "max-true.xml",
        "<aslint-config><max-params>true</max-params></aslint-config>\n",
    );
    let (code, _, err) = run(&dir, &["--load-config", &cfg, "-"], three);
    assert_eq!(code, ExitCode::from(0), "{err}");
    let (code, out, _) = run(&dir, &["--load-config", &cfg, "-"], SEVEN);
    assert_eq!(code, ExitCode::from(1), "{out}");
    // Malformed integer is a fatal config problem (exit 2).
    let cfg = write(
        &dir,
        "max-bad.xml",
        "<aslint-config><max-params>abc</max-params></aslint-config>\n",
    );
    let (code, out, err) = run(&dir, &["--load-config", &cfg, "-"], three);
    assert_eq!(code, ExitCode::from(2), "{out} {err}");
    assert!(
        err.contains("invalid integer value 'abc' for 'max-params'"),
        "{err}"
    );
    // CLI: --enable name=N, bare name takes the default, and
    // --disable wins over config.
    let (code, out, err) = run(&dir, &["--enable", "max-params=2", "-"], three);
    assert_eq!(code, ExitCode::from(1), "{err} {out}");
    let (code, out, err) = run(&dir, &["--enable", "max-params", "-"], three);
    assert_eq!(code, ExitCode::from(0), "{err} {out}");
    let cfg = write(
        &dir,
        "max2.xml",
        "<aslint-config><max-params>2</max-params></aslint-config>\n",
    );
    let (code, out, err) = run(
        &dir,
        &["--load-config", &cfg, "--disable", "max-params", "-"],
        three,
    );
    assert_eq!(code, ExitCode::from(0), "{err} {out}");
    // Malformed CLI value is fatal like an unknown rule.
    let (code, _, err) = run(&dir, &["--enable", "max-params=abc", "-"], three);
    assert_eq!(code, ExitCode::from(2), "{err}");
    assert!(err.contains("max-params=abc"), "{err}");
    let _ = std::fs::remove_dir_all(&dir);
}
