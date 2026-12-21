//! Declaration printing: program/package/class/interface/
//! function/var, metadata, attrs, trivia attachment.

use ash_print::as3::PrintOptions;

use crate::as3::support::{assert_prints, assert_roundtrip, assert_roundtrip_with, print_with};

#[test]
fn whole_program_shapes() {
    assert_prints("", "");
    assert_prints("f();", "f();\n");
    assert_prints("package { }", "package {\n}\n");
    assert_prints(
        "package demo { public class C { } }",
        "package demo {\n    public class C {\n    }\n}\n",
    );
    assert_roundtrip("import a.B;\nimport c.*;\nf();");
    assert_roundtrip("package a.b { import c.d.E; public class C { } }");
    assert_roundtrip("package { var x:int = 1; function f():void {} }");
}

#[test]
fn class_declarations() {
    let src = "package demo {\n\
        public final class Widget extends base.WidgetBase implements Worker, Named {\n\
        private var count:int = 0;\n\
        public function Widget() { super(); }\n\
        public function get size():int { return count; }\n\
        }\n\
        }";
    assert_roundtrip(src);
    assert_prints(
        "package p { dynamic class C { } }",
        "package p {\n    dynamic class C {\n    }\n}\n",
    );
    assert_roundtrip("package p { [Bindable] public class C { } }");
}

#[test]
fn metadata_and_attrs() {
    assert_roundtrip(
        "package p { [Bindable] public class C { [Embed(source=\"img.png\")] public var img:Class; } }",
    );
    assert_roundtrip(
        "package p { public class C { [Event(name=\"change\", type=\"flash.events.Event\")] public function f():void {} } }",
    );
    assert_roundtrip("package p { [RemoteClass(alias=\"com.example.Foo\")] public class C { } }");
    let flat = PrintOptions {
        insert_space_meta_attributes: false,
        ..PrintOptions::default()
    };
    assert_roundtrip_with("package p { [Bindable] public class C { } }", &flat);
    assert_eq!(
        print_with("package p { [Bindable] public class C { } }", &flat),
        "package p {\n    [Bindable] public class C {\n    }\n}\n"
    );
}

#[test]
fn function_declarations() {
    for src in [
        "function f():void {}",
        "function f(a:int, b:String = \"x\", ...rest):Boolean { return true; }",
        "package p { class C { public static function create():C { return new C(); } } }",
        "package p { class C { native function go():void; } }",
        "package p { class C { override function toString():String { return \"C\"; } } }",
        "package p { class C { function set size(v:int):void {} } }",
        "internal function helper(x:*):* { return x; }",
    ] {
        assert_roundtrip(src);
    }
    assert_prints(
        "function f(a:int):void { }",
        "function f(a: int): void {\n}\n",
    );
}

#[test]
fn interface_declarations() {
    assert_roundtrip(
        "package p { public interface Worker extends Named { function work(task:Object):void; function get busy():Boolean; } }",
    );
    assert_prints(
        "package p { interface I { function m():void; } }",
        "package p {\n    interface I {\n        function m(): void;\n    }\n}\n",
    );
}

#[test]
fn variable_declarations() {
    for src in [
        "var x:int;",
        "var x:int = 1, y:String = \"s\", z;",
        "const K:int = 42;",
        "package p { class C { public static const K:int = 42; private var _x:Array; } }",
        "var v:Vector.<int> = new <int>[1];",
        "var s:String? = null;",
        "var any:*;",
    ] {
        assert_roundtrip(src);
    }
    assert_prints("var x:int=1;", "var x: int = 1;\n");
}

#[test]
fn brace_style_option() {
    let options = PrintOptions {
        open_brace_new_line: true,
        ..PrintOptions::default()
    };
    assert_eq!(
        print_with(
            "package p { class C { function f():void { g(); } } }",
            &options
        ),
        "package p\n{\n    class C\n    {\n        function f(): void\n        {\n            g();\n        }\n    }\n}\n"
    );
    assert_roundtrip_with("if (a) { f(); } else { g(); }", &options);
    assert_roundtrip_with(
        "package p { class C { function f():void { g(); } } }",
        &options,
    );
}

#[test]
fn collapse_empty_blocks_option() {
    let options = PrintOptions {
        collapse_empty_blocks: true,
        ..PrintOptions::default()
    };
    assert_eq!(
        print_with("function f():void { }", &options),
        "function f(): void {}\n"
    );
    assert_eq!(print_with("package p { }", &options), "package p {}\n");
    assert_roundtrip_with("class C { function f():void {} }", &options);
}

#[test]
fn indent_options() {
    let tabs = PrintOptions {
        insert_spaces: false,
        tab_size: 4,
        ..PrintOptions::default()
    };
    assert_eq!(
        print_with(
            "package p { class C { function f():void { g(); } } }",
            &tabs
        ),
        "package p {\n\tclass C {\n\t\tfunction f(): void {\n\t\t\tg();\n\t\t}\n\t}\n}\n"
    );
    assert_roundtrip_with(
        "package p { class C { function f():void { g(); } } }",
        &tabs,
    );
    let flat_pkg = PrintOptions {
        indent_package_contents: false,
        ..PrintOptions::default()
    };
    assert_eq!(
        print_with("package p { class C { } }", &flat_pkg),
        "package p {\npublic class C {\n}\n}\n".replace("public ", "")
    );
}

#[test]
fn spacing_options() {
    let tight = PrintOptions {
        insert_space_binary_operators: false,
        insert_space_comma_delimiter: false,
        insert_space_control_flow_keywords: false,
        insert_space_after_type_colon: false,
        insert_space_for_loop_semicolon: false,
        ..PrintOptions::default()
    };
    assert_eq!(print_with("var x:int = a+b;", &tight), "var x:int = a+b;\n");
    assert_eq!(print_with("f(a,b);", &tight), "f(a,b);\n");
    // Merge hazards keep their separating space.
    assert_eq!(print_with("var x = a - -b;", &tight), "var x = a- -b;\n");
    assert_roundtrip_with("var x = a - -b;", &tight);
    assert_roundtrip_with("if (a) { f(a, b + c); }", &tight);
    assert_roundtrip_with("for (var i:int = 0; i < 3; i++) { f(); }", &tight);
    assert_roundtrip_with("var x = a / b;", &tight);
    assert_roundtrip_with("var x = /re/ instanceof Object;", &tight);
}

#[test]
fn trivia_reattachment() {
    let src = "// file header\n\
        package p {\n\
        // before x\n\
        public var x:int = 1; // trail x\n\
\n\
\n\
        public var y:int = 2;\n\
        }\n";
    let printed = print_with(src, &PrintOptions::default());
    assert_eq!(
        printed,
        "// file header\npackage p {\n    // before x\n    public var x: int = 1; // trail x\n\n\n    public var y: int = 2;\n}\n"
    );
    assert_roundtrip(src);
}

#[test]
fn trivia_blank_cap() {
    let src = "f();\n\n\n\n\ng();\n";
    assert_eq!(
        print_with(src, &PrintOptions::default()),
        "f();\n\n\ng();\n"
    );
    let no_blanks = PrintOptions {
        max_preserve_new_lines: 0,
        ..PrintOptions::default()
    };
    assert_eq!(print_with(src, &no_blanks), "f();\ng();\n");
    assert_roundtrip_with(src, &no_blanks);
}

#[test]
fn trivia_comments_inside_bodies() {
    assert_roundtrip(
        "function f():void {\n// lead\nx(); // trail\n/* block */ y();\n/** doc */\nz();\n}\n",
    );
    assert_roundtrip(
        "package p {\n/**\n * Class doc.\n */\npublic class C {\n// member doc\npublic var x:int;\n}\n}\n",
    );
    assert_roundtrip("var x = f(/* arg */ a);\n");
    assert_roundtrip("if (a) {\n// inner\nf();\n}\n");
}
