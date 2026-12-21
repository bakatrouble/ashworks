//! Statement printing and round-trips.

use ash_print::as3::PrintOptions;

use crate::as3::support::{assert_prints, assert_roundtrip, assert_roundtrip_with};

#[test]
fn blocks_and_empty_statements() {
    assert_prints(";", ";\n");
    assert_prints("{}", "{\n}\n");
    assert_prints("{ f(); }", "{\n    f();\n}\n");
    assert_roundtrip("{ { f(); } g(); }");
    assert_roundtrip(";;f();;");
}

#[test]
fn control_flow() {
    for src in [
        "if (a) f();",
        "if (a) { f(); } else { g(); }",
        "if (a) f(); else if (b) g(); else h();",
        "if (a) if (b) f(); else g();",
        "while (a) f();",
        "while (a) { f(); }",
        "do f(); while (a);",
        "do { f(); } while (a);",
        "for (var i:int = 0; i < 10; i++) { f(i); }",
        "for (;;) { break; }",
        "for (var k in obj) { f(k); }",
        "for each (var k:String in obj) { f(k); }",
        "for (k in obj) f(k);",
        "outer: for (;;) { continue outer; }",
        "label: f();",
        "with (obj) { f(); }",
        "with (obj) f();",
    ] {
        assert_roundtrip(src);
    }
}

#[test]
fn if_else_layout() {
    assert_prints(
        "if (a) { f(); } else { g(); }",
        "if (a) {\n    f();\n} else {\n    g();\n}\n",
    );
    let options = PrintOptions {
        insert_new_line_else: true,
        ..PrintOptions::default()
    };
    assert_eq!(
        crate::as3::support::print_with("if (a) { f(); } else { g(); }", &options),
        "if (a) {\n    f();\n}\nelse {\n    g();\n}\n"
    );
    assert_roundtrip_with("if (a) { f(); } else if (b) { g(); }", &options);
}

#[test]
fn switch_statements() {
    assert_prints(
        "switch (v) { case 1: f(); break; default: g(); }",
        "switch (v) {\n    case 1:\n        f();\n        break;\n    default:\n        g();\n}\n",
    );
    assert_roundtrip("switch (v) { case 1: case 2: f(); }");
    assert_roundtrip("switch (v) { }");
    let flat = PrintOptions {
        indent_switch_contents: false,
        ..PrintOptions::default()
    };
    assert_eq!(
        crate::as3::support::print_with("switch (v) { case 1: f(); }", &flat),
        "switch (v) {\n    case 1:\n    f();\n}\n"
    );
    assert_roundtrip_with("switch (v) { case 1: f(); break; default: g(); }", &flat);
}

#[test]
fn try_catch_finally() {
    assert_prints(
        "try { f(); } catch (e:Error) { g(); } finally { h(); }",
        "try {\n    f();\n} catch (e: Error) {\n    g();\n} finally {\n    h();\n}\n",
    );
    assert_roundtrip("try { f(); } catch (e) { g(); } catch (e2:Error) { h(); }");
    assert_roundtrip("try { f(); } finally { h(); }");
    let options = PrintOptions {
        insert_new_line_else: true,
        ..PrintOptions::default()
    };
    assert_roundtrip_with(
        "try { f(); } catch (e:Error) { g(); } finally { h(); }",
        &options,
    );
}

#[test]
fn jumps_and_throw() {
    assert_prints("return;", "return;\n");
    assert_prints("return 1 + 2;", "return 1 + 2;\n");
    assert_prints("throw new Error(\"x\");", "throw new Error(\"x\");\n");
    assert_roundtrip("function f():void { if (a) return; throw b; }");
    assert_roundtrip("while (true) { if (x) continue; break; }");
}

#[test]
fn directives() {
    assert_prints("import a.b.C;", "import a.b.C;\n");
    assert_prints("import a.b.*;", "import a.b.*;\n");
    assert_prints("include \"f.as\";", "include \"f.as\";\n");
    assert_prints("use namespace ns;", "use namespace ns;\n");
    assert_prints("use namespace a.b;", "use namespace a.b;\n");
    assert_prints("use precision 34;", "use precision 34;\n");
    assert_prints("use rounding UP;", "use rounding UP;\n");
    assert_prints(
        "default xml namespace = ns;",
        "default xml namespace = ns;\n",
    );
    assert_prints("namespace ns = \"uri\";", "namespace ns = \"uri\";\n");
    assert_prints(
        "config namespace cfg = \"u\";",
        "config namespace cfg = \"u\";\n",
    );
    assert_roundtrip("use id foo, bar;");
    assert_roundtrip("super(1, 2);");
    assert_roundtrip("class C { function C() { super(1); } }");
}
