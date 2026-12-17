//! Registration/sort/main/CE phase behavior (`FlowAnalyzer`
//! registration + `sortClassDefinitions`, `Compiler` phase
//! gating): duplicate definitions, interface base family,
//! explicit-base intrinsics, topo-ordered `#1017` rows, and
//! CE suppression once the main phase errors.

use crate::common::{TempDir, run_port};

fn compile(temp: &TempDir, args: &[&str]) -> (i32, String, String) {
    let res = run_port(&temp.path, args);
    (res.code, res.stdout, res.stderr)
}

#[test]
fn duplicate_class_only_error_and_suppresses_sort_and_main() {
    let temp = TempDir::new("dupcls");
    // Duplicate + a cycle + a missing base: only `#1018` rows.
    temp.write_src(
        "D.as",
        "class A extends B {}\nclass B extends A {}\nclass A {}\n",
    );
    let (_, _, err) = compile(&temp, &["src/D.as"]);
    assert_eq!(
        err,
        "\n[Compiler] Error #1018: Duplicate class definition: A.\n   src/D.as, Ln 3, Col 7: \n   class A {}\n   ......^\n\n1 error found\n",
        "{err}"
    );
    let temp2 = TempDir::new("dupcls3");
    temp2.write_src("D.as", "class Foo {}\nclass Foo {}\nclass Foo {}\n");
    let (_, _, err2) = compile(&temp2, &["src/D.as"]);
    assert!(err2.contains("Ln 2, Col 7"), "{err2}");
    assert!(err2.contains("Ln 3, Col 7"), "{err2}");
    assert!(err2.ends_with("2 errors found\n"), "{err2}");
    assert!(!err2.contains("#1017"), "{err2}");
}

#[test]
fn duplicate_interface_sorts_and_reports_leftovers() {
    let temp = TempDir::new("dupiface");
    temp.write_src("D.as", "interface I {}\ninterface I {}\ninterface I {}\n");
    let (_, _, err) = compile(&temp, &["src/D.as"]);
    // Two `#1129` rows, then `#1113` for the first two sites
    // (the sort keeps only the last site of the name).
    assert_eq!(err.matches("#1129").count(), 2, "{err}");
    assert_eq!(err.matches("#1113").count(), 2, "{err}");
    assert!(err.ends_with("4 errors found\n"), "{err}");
    assert!(!err.contains("#1017"), "{err}");

    // Class/interface name collision: `#1129` at the interface,
    // `#1113` at the class (either order of kinds).
    let temp2 = TempDir::new("dupmix");
    temp2.write_src("D.as", "class Foo {}\ninterface Foo {}\n");
    let (_, _, err2) = compile(&temp2, &["src/D.as"]);
    assert!(
        err2.contains("#1129: Duplicate interface definition: Foo."),
        "{err2}"
    );
    assert!(
        err2.contains("#1113: Circular type reference was detected in Foo."),
        "{err2}"
    );
    assert!(err2.ends_with("2 errors found\n"), "{err2}");
}

#[test]
fn interface_base_family_rows() {
    let temp = TempDir::new("ibase");
    temp.write_src(
        "I.as",
        "interface J {}\ninterface I extends J, Missing {}\n",
    );
    let (_, _, err) = compile(&temp, &["src/I.as"]);
    // Synthetic Object per interface, then `#1045` for Missing.
    assert_eq!(
        err.matches("#1017: The definition of base class Object")
            .count(),
        2,
        "{err}"
    );
    assert!(
        err.contains("#1045: Interface Missing was not found."),
        "{err}"
    );
    assert!(err.contains("Col 24"), "{err}");
    assert!(err.ends_with("3 errors found\n"), "{err}");
    assert!(!err.contains("#1046"), "{err}");
}

#[test]
fn implements_and_kind_mismatch_rows() {
    let temp = TempDir::new("implmiss");
    temp.write_src("C.as", "class Foo implements Missing {}\n");
    let (_, _, err) = compile(&temp, &["src/C.as"]);
    assert!(
        err.contains("#1045: Interface Missing was not found."),
        "{err}"
    );
    assert!(err.ends_with("2 errors found\n"), "{err}");

    let temp2 = TempDir::new("impclass");
    temp2.write_src("C.as", "class Bar {}\nclass Foo implements Bar {}\n");
    let (_, _, err2) = compile(&temp2, &["src/C.as"]);
    assert!(
        err2.contains("#1142: An interface can only extend other interfaces, but Bar is a class."),
        "{err2}"
    );
    assert!(err2.ends_with("3 errors found\n"), "{err2}");

    let temp3 = TempDir::new("extiface");
    temp3.write_src("C.as", "interface I {}\nclass Foo extends I {}\n");
    let (_, _, err3) = compile(&temp3, &["src/C.as"]);
    assert!(
        err3.contains("#1141: A class can only extend another class, not an interface."),
        "{err3}"
    );
    assert!(err3.ends_with("2 errors found\n"), "{err3}");
}

#[test]
fn explicit_intrinsic_bases_are_unresolved() {
    for (tag, src, name) in [
        ("extobj", "class Foo extends Object {}\n", "Object"),
        ("extarr", "class Foo extends Array {}\n", "Array"),
        ("extint", "class Foo extends int {}\n", "int"),
    ] {
        let temp = TempDir::new(tag);
        temp.write_src("C.as", src);
        let (_, _, err) = compile(&temp, &["src/C.as"]);
        assert!(
            err.contains(&format!(
                "#1017: The definition of base class {name} was not found."
            )),
            "{tag}: {err}"
        );
        assert!(err.contains("Col 19"), "{tag}: {err}");
        assert!(err.ends_with("1 error found\n"), "{tag}: {err}");
    }
    // Dotted bases anchor at (and name) the short segment.
    let temp = TempDir::new("extdot");
    temp.write_src("C.as", "class Foo extends p.Object {}\n");
    let (_, _, err) = compile(&temp, &["src/C.as"]);
    assert!(err.contains("base class Object was not found"), "{err}");
    assert!(err.contains("Col 21"), "{err}");
}

#[test]
fn base_rows_follow_topological_definition_order() {
    let temp = TempDir::new("topo1017");
    temp.write_src("C.as", "class A extends Missing1 {}\nclass B {}\n");
    let (_, _, err) = compile(&temp, &["src/C.as"]);
    let missing = err.find("Missing1").expect("missing row");
    let object = err.find("Object").expect("object row");
    assert!(missing < object, "{err}");
    assert!(err.ends_with("2 errors found\n"), "{err}");
}

#[test]
fn main_phase_errors_suppress_constant_evaluator_rows() {
    // Unknown var type (`#1046`, CE) suppressed by `#1017`.
    let temp = TempDir::new("gate1046");
    temp.write_src("C.as", "class Foo {}\nvar x:Missing;\n");
    let (_, _, err) = compile(&temp, &["src/C.as"]);
    assert!(err.contains("#1017"), "{err}");
    assert!(!err.contains("#1046"), "{err}");
    assert!(err.ends_with("1 error found\n"), "{err}");

    // Strict Vector (`#1172`, CE) suppressed by `#1017`.
    let temp2 = TempDir::new("gate1172");
    temp2.write_src("C.as", "class Foo extends Missing {}\n");
    let (_, _, err2) = compile(&temp2, &["-strict", "src/C.as"]);
    assert_eq!(err2.matches("Error #").count(), 1, "{err2}");
    assert!(!err2.contains("#1172"), "{err2}");

    // Unknown `use namespace` (CE) suppressed by `#1017`; alone
    // it carries code `#1004` and precedes `#1046`.
    let temp3 = TempDir::new("gate1004");
    temp3.write_src("C.as", "use namespace nope;\nvar x:Missing;\n");
    let (_, _, err3) = compile(&temp3, &["src/C.as"]);
    assert!(err3.contains("#1004: Namespace was not found"), "{err3}");
    let ns = err3.find("#1004").expect("ns row");
    let ty = err3.find("#1046").expect("type row");
    assert!(ns < ty, "{err3}");
}

#[test]
fn duplicate_and_cycle_across_include_splice() {
    let temp = TempDir::new("incdup");
    temp.write_src("Main.as", "class Foo {}\n");
    temp.write_src("Inc.as", "class Foo {}\n");
    let (_, _, err) = compile(&temp, &["-in", "src/Inc.as", "src/Main.as"]);
    assert_eq!(
        err,
        "\n[Compiler] Error #1018: Duplicate class definition: Foo.\n   src/Main.as, Ln 1, Col 7: \n   class Foo {}\n   ......^\n\n1 error found\n",
        "{err}"
    );

    let temp2 = TempDir::new("inccyc");
    temp2.write_src("Main.as", "class A extends B {}\n");
    temp2.write_src("Inc.as", "class B extends A {}\n");
    let (_, _, err2) = compile(&temp2, &["-in", "src/Inc.as", "src/Main.as"]);
    assert!(
        err2.contains("#1113: Circular type reference was detected in B."),
        "{err2}"
    );
    assert!(
        err2.contains("#1113: Circular type reference was detected in A."),
        "{err2}"
    );
    assert!(err2.ends_with("2 errors found\n"), "{err2}");
}

#[test]
fn sanity_args_carry_reference_names() {
    let temp = TempDir::new("sanargs");
    temp.write_src("C.as", "class Foo extends Missing {}\n");
    let (_, _, err) = compile(&temp, &["-sanity", "src/C.as"]);
    assert!(
        err.contains("mesg = code=1017; arg1=Missing; arg2=; arg3="),
        "{err}"
    );
    let temp2 = TempDir::new("sanargs2");
    temp2.write_src("C.as", "class Foo {}\nclass Foo {}\n");
    let (_, _, err2) = compile(&temp2, &["-sanity", "src/C.as"]);
    assert!(
        err2.contains("mesg = code=1018; arg1=Foo; arg2=; arg3="),
        "{err2}"
    );
    let temp3 = TempDir::new("sanargs3");
    temp3.write_src("C.as", "trace(1);\n");
    let (_, _, err3) = compile(&temp3, &["-sanity", "-use", "nope::ns", "src/C.as"]);
    assert!(
        err3.contains("mesg = code=1004; arg1=; arg2=; arg3="),
        "{err3}"
    );
}

#[test]
fn strict_undefined_calls_include_resolver_builtins() {
    // `trace`/`parseInt`/`new Array` are flex-driver builtins
    // for the resolver but undefined in asc-alone strict mode.
    for (tag, src, name) in [
        ("sb-trace", "trace(1);\n", "trace"),
        ("sb-print", "print(1);\n", "print"),
        ("sb-parse", "parseInt('3');\n", "parseInt"),
        ("sb-newarr", "var x = new Array();\n", "Array"),
    ] {
        let temp = TempDir::new(tag);
        temp.write_src("S.as", src);
        let (_, _, err) = compile(&temp, &["-strict", "src/S.as"]);
        assert!(
            err.contains(&format!(
                "#1180: Call to a possibly undefined method {name}."
            )),
            "{tag}: {err}"
        );
        assert!(err.ends_with("2 errors found\n"), "{tag}: {err}");
    }
    // Defined names shadow: a parameter or a later function
    // definition makes the call defined.
    let temp = TempDir::new("sb-shadow");
    temp.write_src("S.as", "function f(trace:*):void { trace(1); }\n");
    let (_, _, err) = compile(&temp, &["-strict", "src/S.as"]);
    assert!(!err.contains("#1180"), "{err}");
    let temp2 = TempDir::new("sb-later");
    temp2.write_src("S.as", "foo();\nfunction foo():void {}\n");
    let (_, _, err2) = compile(&temp2, &["-strict", "src/S.as"]);
    assert!(!err2.contains("#1180"), "{err2}");
    // Non-strict stays dynamic.
    let temp3 = TempDir::new("sb-non");
    temp3.write_src("S.as", "trace(1);\nparseInt('3');\n");
    let (code, _, err3) = compile(&temp3, &["src/S.as"]);
    assert_eq!(code, 0, "{err3}");
    assert!(temp3.path.join("src/S.abc").exists(), "{err3}");
}

#[test]
fn strict_call_ordering_function_bodies_before_vector_import() {
    // In-function calls report before `#1172`; top-level calls
    // after it. Signature `#1046` precedes the same function's
    // body calls; binding `#1046` follows them.
    let temp = TempDir::new("ord-fn");
    temp.write_src("S.as", "function f():void { foo(); }\n");
    let (_, _, err) = compile(&temp, &["-strict", "src/S.as"]);
    let call = err.find("#1180").expect("call row");
    let vector = err.find("#1172").expect("vector row");
    assert!(call < vector, "{err}");

    let temp2 = TempDir::new("ord-top");
    temp2.write_src("S.as", "foo();\nfunction f():void { bar(); }\n");
    let (_, _, err2) = compile(&temp2, &["-strict", "src/S.as"]);
    let bar = err2.find("method bar").expect("bar row");
    let vector2 = err2.find("#1172").expect("vector row");
    let foo = err2.find("method foo").expect("foo row");
    assert!(bar < vector2 && vector2 < foo, "{err2}");

    let temp3 = TempDir::new("ord-sig");
    temp3.write_src("S.as", "function f(a:Missing):void { foo(); }\n");
    let (_, _, err3) = compile(&temp3, &["-strict", "src/S.as"]);
    let sig = err3.find("#1046").expect("sig row");
    let call3 = err3.find("#1180").expect("call row");
    assert!(sig < call3, "{err3}");
}

#[test]
fn strict_vector_import_is_per_program_segment() {
    let temp = TempDir::new("seg1172");
    temp.write_src("Main.as", "trace(1);\n");
    temp.write_src("Inc.as", "print(2);\n");
    let (_, _, err) = compile(&temp, &["-strict", "-in", "src/Inc.as", "src/Main.as"]);
    assert_eq!(err.matches("#1172").count(), 2, "{err}");
    assert!(err.ends_with("4 errors found\n"), "{err}");
}

#[test]
fn void_type_positions_are_parse_errors() {
    // `#1135` for binding/parameter/catch types; return `void`
    // stays valid. Errors are parse-phase: no later diagnostics.
    for (tag, src) in [
        ("void-var", "var x:void;\n"),
        ("void-param", "function f(a:void):void {}\n"),
        ("void-member", "class Foo { var x:void; }\n"),
        ("void-local", "function f():void { var x:void; }\n"),
        ("void-catch", "try {} catch(e:void) {}\n"),
        ("void-for", "for (var i:void = 0;;) {}\n"),
    ] {
        let temp = TempDir::new(tag);
        temp.write_src("V.as", src);
        let (_, _, err) = compile(&temp, &["src/V.as"]);
        assert!(
            err.contains("#1135: Syntax error: void is not a valid type."),
            "{tag}: {err}"
        );
        assert!(!err.contains("#1017"), "{tag}: {err}");
        assert!(err.ends_with("1 error found\n"), "{tag}: {err}");
    }
    let temp = TempDir::new("void-two");
    temp.write_src("V.as", "var a:void;\nvar b:void;\n");
    let (_, _, err) = compile(&temp, &["src/V.as"]);
    assert!(err.ends_with("2 errors found\n"), "{err}");
    let temp2 = TempDir::new("void-ret");
    temp2.write_src("V.as", "function f():void {}\nf();\n");
    let (code, _, err2) = compile(&temp2, &["src/V.as"]);
    assert_eq!(code, 0, "{err2}");
    assert!(temp2.path.join("src/V.abc").exists(), "{err2}");
    // `void` as a base is a `#1084` identifier error instead.
    let temp3 = TempDir::new("void-base");
    temp3.write_src("V.as", "class Foo extends void {}\n");
    let (_, _, err3) = compile(&temp3, &["src/V.as"]);
    assert!(
        err3.contains("#1084: Syntax error: expecting identifier before void."),
        "{err3}"
    );
    assert!(err3.ends_with("1 error found\n"), "{err3}");
}

#[test]
fn package_after_statement_is_1083() {
    let temp = TempDir::new("pkg-after");
    temp.write_src("P.as", "trace(1);\npackage p {}\n");
    let (_, _, err) = compile(&temp, &["src/P.as"]);
    assert_eq!(
        err,
        "\n[Compiler] Error #1083: Syntax error: package is unexpected.\n   src/P.as, Ln 2, Col 1: \n   package p {}\n   ^\n\n1 error found\n",
        "{err}"
    );
    // Packages first, then statements: fine.
    let temp2 = TempDir::new("pkg-first");
    temp2.write_src("P.as", "package p {}\ntrace(1);\n");
    let (code, _, err2) = compile(&temp2, &["src/P.as"]);
    assert_eq!(code, 0, "{err2}");
    assert!(temp2.path.join("src/P.abc").exists(), "{err2}");
}

#[test]
fn duplicate_parse_rows_reported_once() {
    let temp = TempDir::new("dupparse");
    temp.write_src("P.as", "var x: = 3;\n");
    let (_, _, err) = compile(&temp, &["src/P.as"]);
    assert_eq!(
        err,
        "\n[Compiler] Error #1084: Syntax error: expecting identifier before assign.\n   src/P.as, Ln 1, Col 8: \n   var x: = 3;\n   .......^\n\n1 error found\n",
        "{err}"
    );
}

#[test]
fn vector_template_arg_reports_at_type_start() {
    let temp = TempDir::new("vect");
    temp.write_src("V.as", "var y:Vector.<Missing2>;\n");
    let (_, _, err) = compile(&temp, &["src/V.as"]);
    assert!(
        err.contains("constant: Missing2.") && err.contains("Col 7"),
        "{err}"
    );
    assert!(!err.contains("constant: Vector."), "{err}");
    assert!(err.ends_with("1 error found\n"), "{err}");
}
