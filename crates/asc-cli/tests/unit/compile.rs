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
fn circular_self_extends_is_1113_at_name() {
    let temp = TempDir::new("cycself");
    temp.write_src("C.as", "class A extends A {}\n");
    let (code, _, err) = compile(&temp, &["src/C.as"]);
    assert_eq!(code, 0);
    assert_eq!(
        err,
        "\n[Compiler] Error #1113: Circular type reference was detected in A.\n   src/C.as, Ln 1, Col 7: \n   class A extends A {}\n   ......^\n\n1 error found\n"
    );
    assert!(!temp.path.join("src/C.abc").exists());
}

#[test]
fn circular_pair_and_downstream_class() {
    let temp = TempDir::new("cycpair");
    temp.write_src(
        "C.as",
        "class A extends B {}\nclass B extends C {}\nclass C extends A {}\nclass D extends A {}\n",
    );
    let (_, _, err) = compile(&temp, &["src/C.as"]);
    assert_eq!(
        err,
        "\n[Compiler] Error #1113: Circular type reference was detected in A.\n   src/C.as, Ln 1, Col 7: \n   class A extends B {}\n   ......^\n\n[Compiler] Error #1113: Circular type reference was detected in B.\n   src/C.as, Ln 2, Col 7: \n   class B extends C {}\n   ......^\n\n[Compiler] Error #1113: Circular type reference was detected in C.\n   src/C.as, Ln 3, Col 7: \n   class C extends A {}\n   ......^\n\n[Compiler] Error #1113: Circular type reference was detected in D.\n   src/C.as, Ln 4, Col 7: \n   class D extends A {}\n   ......^\n\n4 errors found\n"
    );
    // Acyclic chain: no #1113, only the implicit-Object #1017.
    let temp2 = TempDir::new("acycl");
    temp2.write_src("C.as", "class A {}\nclass B extends A {}\n");
    let (_, _, err2) = compile(&temp2, &["src/C.as"]);
    assert!(!err2.contains("#1113"), "{err2}");
    assert!(
        err2.contains("Error #1017: The definition of base class Object"),
        "{err2}"
    );
    assert!(err2.ends_with("1 error found\n"), "{err2}");
}

#[test]
fn circular_interfaces_and_implements() {
    let temp = TempDir::new("cycint");
    temp.write_src(
        "I.as",
        "interface J extends K {}\ninterface K extends J {}\n",
    );
    let (_, _, err) = compile(&temp, &["src/I.as"]);
    assert_eq!(
        err,
        "\n[Compiler] Error #1113: Circular type reference was detected in J.\n   src/I.as, Ln 1, Col 11: \n   interface J extends K {}\n   ..........^\n\n[Compiler] Error #1113: Circular type reference was detected in K.\n   src/I.as, Ln 2, Col 11: \n   interface K extends J {}\n   ..........^\n\n2 errors found\n"
    );
    let temp2 = TempDir::new("cycmix");
    temp2.write_src(
        "M.as",
        "class A extends B implements I {}\ninterface I extends C {}\nclass B {}\nclass C extends A {}\n",
    );
    let (_, _, err2) = compile(&temp2, &["src/M.as"]);
    assert!(
        err2.contains("#1113: Circular type reference was detected in A."),
        "{err2}"
    );
    assert!(
        err2.contains("#1113: Circular type reference was detected in I."),
        "{err2}"
    );
    assert!(
        err2.contains("#1113: Circular type reference was detected in C."),
        "{err2}"
    );
    assert!(!err2.contains("in B."), "{err2}");
    assert!(err2.ends_with("3 errors found\n"), "{err2}");
}

#[test]
fn circular_implicit_object_self() {
    let temp = TempDir::new("cycobj");
    temp.write_src("O.as", "class Object {}\nclass Widget extends Object {}\n");
    let (_, _, err) = compile(&temp, &["src/O.as"]);
    assert_eq!(
        err,
        "\n[Compiler] Error #1113: Circular type reference was detected in Object.\n   src/O.as, Ln 1, Col 7: \n   class Object {}\n   ......^\n\n[Compiler] Error #1113: Circular type reference was detected in Widget.\n   src/O.as, Ln 2, Col 7: \n   class Widget extends Object {}\n   ......^\n\n2 errors found\n"
    );
    // Source order across packages: package member before the
    // later top-level definition.
    let temp2 = TempDir::new("cycpkg");
    temp2.write_src(
        "P.as",
        "package foo { class A extends Object {} }\nclass Object {}\n",
    );
    let (_, _, err2) = compile(&temp2, &["src/P.as"]);
    assert_eq!(
        err2,
        "\n[Compiler] Error #1113: Circular type reference was detected in A.\n   src/P.as, Ln 1, Col 21: \n   package foo { class A extends Object {} }\n   ....................^\n\n[Compiler] Error #1113: Circular type reference was detected in Object.\n   src/P.as, Ln 2, Col 7: \n   class Object {}\n   ......^\n\n2 errors found\n"
    );
}

#[test]
fn circular_with_members_terminates_and_suppresses_later_phases() {
    // Members in a cyclic class hang the open-world resolver's
    // interface walk without the cycle abort (regression shape).
    let temp = TempDir::new("cycmem");
    temp.write_src("C.as", "class A extends A { var x:int; }\nvar y:int;\n");
    let (code, _, err) = compile(&temp, &["src/C.as"]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(
        err,
        "\n[Compiler] Error #1113: Circular type reference was detected in A.\n   src/C.as, Ln 1, Col 7: \n   class A extends A { var x:int; }\n   ......^\n\n1 error found\n"
    );
    assert!(!temp.path.join("src/C.abc").exists());
    // Strict mode adds nothing once the cycle aborts the compile.
    let temp2 = TempDir::new("cycstrict");
    temp2.write_src("C.as", "class A extends A {}\n");
    let (_, _, err2) = compile(&temp2, &["-strict", "src/C.as"]);
    assert!(err2.contains("#1113"), "{err2}");
    assert!(!err2.contains("#1172"), "{err2}");
    assert!(err2.ends_with("1 error found\n"), "{err2}");
}

#[test]
fn circular_in_imported_file_aborts_main_compile() {
    let temp = TempDir::new("cycimp");
    temp.write_src("Imp.as", "class A extends A {}\n");
    temp.write_src("Main.as", "var x:int;\n");
    let (_, _, err) = compile(&temp, &["-import", "src/Imp.as", "src/Main.as"]);
    assert_eq!(
        err,
        "\n[Compiler] Error #1113: Circular type reference was detected in A.\n   src/Imp.as, Ln 1, Col 7: \n   class A extends A {}\n   ......^\n\n1 error found\n"
    );
    assert!(!temp.path.join("src/Main.abc").exists());
}

/// Emit `src` to `.abc` bytes through the shared abc emitter
/// (the producing compile's resolution is asc-alone strict, so
/// fixtures are generated directly).
fn emit_abc(src: &str) -> Vec<u8> {
    let program = asc_frontend::parser::parse(src).expect("parse fixture");
    let mut emitter = abc::Emitter::new();
    emitter
        .emit_program_with(&program, None)
        .expect("emit fixture");
    emitter.finish()
}

#[test]
fn abc_import_registers_script_names_in_strict_mode() {
    let temp = TempDir::new("abcimp");
    let lib = emit_abc(
        "package {\n  public function libfn() { return 7; }\n  public var libvar = 3;\n}\n",
    );
    std::fs::write(temp.path.join("src/Lib.abc"), &lib).expect("write abc");
    let harvest = asc_cli::abc_import::harvest(&lib);
    assert!(harvest.names.contains("libfn"), "{:?}", harvest.names);
    assert!(harvest.names.contains("libvar"), "{:?}", harvest.names);
    temp.write_src(
        "Main.as",
        "package {\n  public function main() {\n    var v = libfn();\n    var w = libvar;\n    return v;\n  }\n}\n",
    );
    let (_, _, err) = compile(&temp, &["-strict", "-import", "src/Lib.abc", "src/Main.as"]);
    assert!(!err.contains("#1180"), "{err}");
    assert!(!err.contains("#1120"), "{err}");
}

#[test]
fn abc_import_registers_class_types_and_bases() {
    let temp = TempDir::new("abccls");
    let lib = emit_abc(
        "package {\n  public class Lib {\n    public static function help() { return 42; }\n  }\n}\n",
    );
    std::fs::write(temp.path.join("src/Lib.abc"), &lib).expect("write abc");
    let harvest = asc_cli::abc_import::harvest(&lib);
    assert!(harvest.types.contains("Lib"), "{:?}", harvest.types);
    assert_eq!(harvest.sites.len(), 1);
    assert_eq!(harvest.sites[0].qualified, "Lib");
    temp.write_src(
        "Main.as",
        "package {\n  public class Main extends Lib {\n    public function go():Lib { var w:Lib; return w; }\n  }\n}\n",
    );
    let (code, _, err) = compile(&temp, &["-import", "src/Lib.abc", "src/Main.as"]);
    assert_eq!(code, 0, "{err}");
    assert!(!err.contains("#1017"), "{err}");
    assert!(!err.contains("#1046"), "{err}");
    assert!(temp.path.join("src/Main.abc").exists(), "{err}");
}

/// `-f` flow-graph dump is a named gate (`FlowGraphEmitter`
/// has no port): the flag is accepted, prints nothing to
/// stdout, and the compile otherwise proceeds normally.
#[test]
fn flow_flag_is_accepted_and_gated() {
    let temp = TempDir::new("flowgate");
    temp.write_src("F.as", "function f() { return 1; }\n");
    let (code, out, err) = compile(&temp, &["-f", "src/F.as"]);
    assert_eq!(code, 0, "{err}");
    assert!(out.is_empty(), "{out}");
    assert!(temp.path.join("src/F.abc").exists(), "{err}");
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
