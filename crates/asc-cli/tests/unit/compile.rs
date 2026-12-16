//! Compile pipeline: valid/invalid sources, asc-alone name rules,
//! imports/includes, and multi-file runs.

use crate::common::{TempDir, abc_summary, run_port};

fn compile(temp: &TempDir, args: &[&str]) -> (i32, String, String) {
    let res = run_port(&temp.path, args);
    (res.code, res.stdout, res.stderr)
}

#[test]
fn valid_script_writes_abc_and_summary() {
    let temp = TempDir::new("valid");
    temp.write_src("Good.as", "var x = 1;\n");
    let (code, out, err) = compile(&temp, &["src/Good.as"]);
    assert_eq!(code, 0);
    assert!(out.is_empty());
    let abc = std::fs::read(temp.path.join("src/Good.abc")).expect("abc written");
    assert_eq!(err, format!("\nGood.abc, {} bytes written\n", abc.len()));
    let summary = abc_summary(&abc);
    assert!(summary.starts_with("ver=16.46"), "{summary}");
    assert!(summary.contains("\"x\""), "{summary}");
}

#[test]
fn trace_script_keeps_trace_call() {
    let temp = TempDir::new("trace");
    temp.write_src("T.as", "trace(\"hi\");\n");
    let (code, _, err) = compile(&temp, &["src/T.as"]);
    assert_eq!(code, 0, "{err}");
    let abc = std::fs::read(temp.path.join("src/T.as".replace(".as", ".abc"))).expect("abc");
    let summary = abc_summary(&abc);
    assert!(summary.contains("\"trace\""), "{summary}");
    assert!(summary.contains("\"hi\""), "{summary}");
}

#[test]
fn syntax_error_block_and_summary_exit_zero() {
    let temp = TempDir::new("bad");
    temp.write_src("Bad.as", "var x = 1 + ;\n");
    let (code, out, err) = compile(&temp, &["src/Bad.as"]);
    assert_eq!(code, 0);
    assert!(out.is_empty());
    assert_eq!(
        err,
        "\n[Compiler] Error #1084: Syntax error: expecting identifier before semicolon.\n   src/Bad.as, Ln 1, Col 13: \n   var x = 1 + ;\n   ............^\n\n1 error found\n"
    );
    assert!(!temp.path.join("src/Bad.abc").exists());
}

#[test]
fn multiple_files_each_report_their_own_summary() {
    let temp = TempDir::new("multi");
    temp.write_src("Good.as", "var x = 1;\n");
    temp.write_src("Bad.as", "var x = 1 + ;\n");
    let (code, _, err) = compile(&temp, &["src/Good.as", "src/Bad.as"]);
    assert_eq!(code, 0);
    assert!(temp.path.join("src/Good.abc").exists());
    assert!(err.contains("Good.abc,"));
    assert!(err.contains("1 error found"));
    assert!(err.ends_with("1 error found\n"));
}

#[test]
fn implicit_object_and_explicit_base_errors() {
    let temp = TempDir::new("implicit");
    temp.write_src("C.as", "package { public class C {} }\n");
    let (code, _, err) = compile(&temp, &["src/C.as"]);
    assert_eq!(code, 0);
    assert!(
        err.contains("[Compiler] Error #1017: The definition of base class Object was not found."),
        "{err}"
    );
    assert!(err.ends_with("1 error found\n"));
    assert!(!temp.path.join("src/C.abc").exists());

    let temp2 = TempDir::new("explicit");
    temp2.write_src("C.as", "package { public class C extends Missing {} }\n");
    let (_, _, err2) = compile(&temp2, &["src/C.as"]);
    assert!(err2.contains("base class Missing was not found"), "{err2}");
    assert!(err2.contains("Col 34"), "{err2}");
}

#[test]
fn undefined_annotation_types_error_but_casts_stay_dynamic() {
    let temp = TempDir::new("types");
    temp.write_src("T.as", "var x:int = 1;\n");
    let (_, _, err) = compile(&temp, &["src/T.as"]);
    assert!(
        err.contains(
            "[Compiler] Error #1046: Type was not found or was not a compile-time constant: int."
        ),
        "{err}"
    );
    assert!(err.contains("Col 7"), "{err}");

    let temp2 = TempDir::new("cast");
    temp2.write_src("T.as", "var x = 1 as int;\n");
    let (code, _, err2) = compile(&temp2, &["src/T.as"]);
    assert_eq!(code, 0, "{err2}");
    assert!(temp2.path.join("src/T.abc").exists(), "{err2}");

    let temp3 = TempDir::new("dotted");
    temp3.write_src("T.as", "var x:flash.utils.Vector;\n");
    let (_, _, err3) = compile(&temp3, &["src/T.as"]);
    assert!(err3.contains("constant: Vector."), "{err3}");
    assert!(err3.contains("Col 19"), "{err3}");
}

#[test]
fn strict_mode_reports_vector_and_undefined_calls() {
    let temp = TempDir::new("strict");
    temp.write_src("Foo.as", "foo();\n");
    let (_, _, err) = compile(&temp, &["-strict", "src/Foo.as"]);
    assert!(
        err.contains("Error #1172: Definition __AS3__.vec:Vector could not be found."),
        "{err}"
    );
    assert!(
        err.contains("Error #1180: Call to a possibly undefined method foo."),
        "{err}"
    );
    assert!(err.ends_with("2 errors found\n"), "{err}");
    // Non-strict: the same bare call is dynamic and compiles.
    let temp2 = TempDir::new("nonstrict");
    temp2.write_src("Foo.as", "foo();\n");
    let (code, _, err2) = compile(&temp2, &["src/Foo.as"]);
    assert_eq!(code, 0, "{err2}");
    assert!(temp2.path.join("src/Foo.abc").exists());
}

#[test]
fn imports_missing_include_missing_and_include_splice() {
    let temp = TempDir::new("imp");
    temp.write_src("Good.as", "var x = 1;\n");
    let (_, _, err) = compile(&temp, &["-import", "src/NoSuch.as", "src/Good.as"]);
    assert!(
        err.contains("Error #1063: Unable to open file: src/NoSuch.as."),
        "{err}"
    );
    assert!(err.ends_with("1 error found\n"), "{err}");
    assert!(!temp.path.join("src/Good.abc").exists());

    let temp2 = TempDir::new("incmiss");
    temp2.write_src("Good.as", "var x = 1;\n");
    let (code, _, err2) = compile(&temp2, &["-in", "src/NoSuch.as", "src/Good.as"]);
    assert_eq!(code, 0);
    assert_eq!(err2, "File not found\n");
    assert!(!temp2.path.join("src/Good.abc").exists());

    let temp3 = TempDir::new("inc");
    temp3.write_src("Good.as", "var x = 1;\n");
    temp3.write_src("Inc.as", "var y = 2;\n");
    let (code, _, err3) = compile(&temp3, &["-in", "src/Inc.as", "src/Good.as"]);
    assert_eq!(code, 0, "{err3}");
    let abc = std::fs::read(temp3.path.join("src/Good.abc")).expect("abc");
    let summary = abc_summary(&abc);
    assert!(summary.contains("\"y\""), "{summary}");
}

#[test]
fn use_namespace_missing_vs_declared_and_dialect_as3() {
    let temp = TempDir::new("use");
    temp.write_src("Good.as", "var x = 1;\n");
    let (_, _, err) = compile(&temp, &["-use", "foo", "src/Good.as"]);
    assert!(
        err.contains("Error #1004: Namespace was not found"),
        "{err}"
    );

    let temp2 = TempDir::new("usedef");
    temp2.write_src("U.as", "namespace foo;\nvar x = 1;\n");
    let (code, _, err2) = compile(&temp2, &["-use", "foo", "src/U.as"]);
    assert_eq!(code, 0, "{err2}");
    assert!(temp2.path.join("src/U.abc").exists());

    let temp3 = TempDir::new("as3");
    temp3.write_src("Good.as", "var x = 1;\n");
    let (_, _, err3) = compile(&temp3, &["-AS3", "src/Good.as"]);
    assert!(
        err3.contains("Error #1004: Namespace was not found"),
        "{err3}"
    );
    assert!(!temp3.path.join("src/Good.abc").exists());
}

#[test]
fn empty_and_extension_variants() {
    let temp = TempDir::new("empty");
    temp.write_src("E.as", "");
    let (code, _, err) = compile(&temp, &["src/E.as"]);
    assert_eq!(code, 0, "{err}");
    assert!(temp.path.join("src/E.abc").exists());

    let temp2 = TempDir::new("noext");
    temp2.write_src("Noext", "var x = 1;\n");
    let (code, _, err2) = compile(&temp2, &["src/Noext"]);
    assert_eq!(code, 0, "{err2}");
    assert!(temp2.path.join("src/Noext.abc").exists());

    let temp3 = TempDir::new("esjs");
    temp3.write_src("E.es", "var x = 1;\n");
    temp3.write_src("J.js", "var x = 1;\n");
    assert_eq!(compile(&temp3, &["src/E.es"]).0, 0);
    assert_eq!(compile(&temp3, &["src/J.js"]).0, 0);
    assert!(temp3.path.join("src/E.abc").exists());
    assert!(temp3.path.join("src/J.abc").exists());
}
