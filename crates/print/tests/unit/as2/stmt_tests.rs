//! Statement printing: blocks, control flow, loop forms,
//! switch/try assembly, jumps, directives and timeline forms.

use ash_print::as2::PrintOptions;

use crate::as2::support::{assert_prints, assert_roundtrip, assert_roundtrip_with};

#[test]
fn blocks_and_empty() {
    assert_prints("{}", "{\n}\n");
    assert_prints("{ f(); }", "{\n    f();\n}\n");
    assert_prints(";", "");
    assert_prints("", "");
    assert_roundtrip("{ { f(); } g(); }");
    assert_roundtrip(";;f();;");
    assert_roundtrip("{ var inside = 1; trace(inside); }");
}

#[test]
fn if_else_layout() {
    assert_prints(
        "if (a) { f(); } else { g(); }",
        "if (a) {\n    f();\n} else {\n    g();\n}\n",
    );
    assert_prints("if (a) f(); else g();", "if (a) f() else g();\n");
    for src in [
        "if (a) { f(); }",
        "if (a) f();",
        "if (a) { f(); } else if (b) { g(); } else { h(); }",
        "if (a) if (b) f(); else g();",
        "if ((a)) { f(); }",
        "while (a) { if (b) break; else continue; }",
    ] {
        assert_roundtrip(src);
    }
    // The else of a nested if binds to the inner if.
    assert_roundtrip("if (a) { if (b) f(); } else g();");
    let options = PrintOptions {
        insert_new_line_else: true,
        ..PrintOptions::default()
    };
    assert_roundtrip_with("if (a) { f(); } else if (b) { g(); }", &options);
    assert_roundtrip_with("try { f(); } catch (e) { g(); } finally { h(); }", &options);
}

#[test]
fn loops() {
    assert_prints(
        "for (var i = 0; i < 3; i++) { trace(i); }",
        "for (var i = 0; i < 3; i++) {\n    trace(i);\n}\n",
    );
    for src in [
        "for (;;) { break; }",
        "for (var i = 0;; i++) { break; }",
        "for (; i < 3;) { i++; }",
        "for (i = 0; i < 3; i++, j--) { trace(i); }",
        "for (var a = 0, b = 3; a < b; a++, b--) { trace(a); }",
        "for (var k in obj) { trace(k); }",
        "for (idx in arr) trace(idx);",
        "for (var q = 0; q < 3; q++) trace(q);",
        "while (x) x--;",
        "while (true) { if (x++ == 2) { continue; } break; }",
        "do { x--; } while (x > 0);",
        // A braceless do body carries no `;` before `while`
        // (the do production matches `while` directly).
        "do x++ while (x > 0);",
        "do while (a) x++ while (b);",
        "do var y = 1 while (b);",
    ] {
        assert_roundtrip(src);
    }
    assert_prints("do x++ while (x > 0);", "do x++ while (x > 0);\n");
}

#[test]
fn labeled_statements() {
    assert_prints(
        "loop1: while (x) { break loop1; }",
        "loop1: while (x) {\n    break loop1;\n}\n",
    );
    assert_roundtrip("lbl: { f(); }");
    assert_roundtrip("outer: for (;;) { continue outer; }");
    assert_roundtrip("while (x) { break; }");
}

#[test]
fn switch_statements() {
    assert_prints(
        "switch (x) { case 1: trace(1); break; case 2: case 3: trace(2); default: trace(3); }",
        "switch (x) {\n    case 1:\n        trace(1);\n        break;\n    case 2:\n    case 3:\n        trace(2);\n    default:\n        trace(3);\n}\n",
    );
    for src in [
        "switch (x) { }",
        "switch (x) { trace(0); case 1: trace(1); }",
        "switch (x) { case 2: { trace(2); break; } case c: trace(3); }",
        "switch (x) { default: trace(1); }",
        "switch (x) { case true: }",
        "switch ((x)) { case a ? b : c: trace(1); }",
    ] {
        assert_roundtrip(src);
    }
    let flat = PrintOptions {
        indent_switch_contents: false,
        ..PrintOptions::default()
    };
    assert_roundtrip_with("switch (v) { case 1: f(); break; default: g(); }", &flat);
}

#[test]
fn try_catch_finally() {
    assert_prints(
        "try { f(); } catch (e) { g(); }",
        "try {\n    f();\n} catch (e) {\n    g();\n}\n",
    );
    for src in [
        "try { f(); } catch (e:Error) { g(); } catch (e2) { h(); } finally { i(); }",
        "try { f(); } finally { h(); }",
        "try { } catch (e) { g(); }",
        "try { throw x; } catch (e:MovieClip) { g(); } catch (e2:Number) { h(); } catch (e3) { i(); }",
    ] {
        assert_roundtrip(src);
    }
    // An empty finally vec is the parser's no-finally shape.
    assert_prints("try { f(); } finally { }", "try {\n    f();\n}\n");
    assert_roundtrip("try { f(); } finally { }");
}

#[test]
fn jumps_return_throw() {
    assert_prints("return;", "return;\n");
    assert_prints("return 1 + 2;", "return 1 + 2;\n");
    assert_prints("return (1, 2);", "return (1, 2);\n");
    assert_prints("return ((1));", "return ((1));\n");
    assert_prints("throw x;", "throw x;\n");
    assert_prints("throw (a, b);", "throw a, b;\n");
    assert_prints("throw ((x));", "throw ((x));\n");
    assert_prints("break loop1;", "break loop1;\n");
    assert_roundtrip("function f() { if (a) return; throw b; }");
    assert_roundtrip("function f() { return {a: 1}; }");
    assert_roundtrip("function f() { return function() { return 1; }; }");
}

#[test]
fn directives_and_timeline() {
    assert_prints("import a.b.C;", "import a.b.C;\n");
    assert_prints("import C;", "import C;\n");
    assert_prints("#include \"x.as\"", "#include \"x.as\"\n");
    assert_roundtrip("#include \"x.as\"\ntrace(1);");
    assert_prints(
        "on (press) { trace(1); }",
        "on (press) {\n    trace(1);\n}\n",
    );
    assert_roundtrip("onClipEvent (load) trace(1);");
    assert_roundtrip("on (release) if (a) { f(); }");
    assert_roundtrip("function f() { @PCode { Push 1 } }");
    assert_prints(
        "ifFrameLoaded (2) trace(\"x\");",
        "ifFrameLoaded (2) trace(\"x\");\n",
    );
    assert_roundtrip("ifFrameLoaded (\"scene\", frame) { trace(1); }");
    assert_roundtrip("ifFrameLoaded (3) if (a) { trace(1); }");
    assert_prints(
        "tellTarget (x) { trace(1); }",
        "tellTarget (x) {\n    trace(1);\n}\n",
    );
    assert_prints("tellTarget (x);", "tellTarget (x) {\n}\n");
    assert_roundtrip("tellTarget (x) trace(1);");
    assert_roundtrip("with (doc) { trace(title); }");
    assert_prints("with (doc) trace(t);", "with (doc) trace(t);\n");
}
