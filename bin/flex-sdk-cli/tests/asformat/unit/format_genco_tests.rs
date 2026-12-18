//! Genco-only pins (follow-up 5 retired the legacy writer):
//! every corpus input formats successfully and idempotently
//! across the option matrix, and parse-gate refusals carry the
//! exact pre-retirement error strings (see
//! `docs/workflow/formatter-linter.md` §8).

use flex_sdk_cli::asformat::{FormatOptions, format_source};

const CORPUS: &[&str] = &[
    "package p{\npublic class C{\npublic function f():void{\nx=1;\n}\n}\n}\n",
    "// head\npackage p {\n// own line\npublic var x:int = 1; // trail\n/* block\n   kept  */\npublic var y:int = 2;\n}\n",
    "var a = 1;\n\n\n\n\nvar b = 2;\n",
    "\n\nvar a = 1;\n",
    "package p {\r\nvar x:int=1;\r\n}\r\n",
    "var a:int=1+2*3;var b=a[0];f( a ,b );x.y::z;var c=!flag;var d=a+-b;\n",
    "var o:Object = {a:1,b:2};\n",
    "function f():void{\nreturn\nx;\n}\n",
    "var a = 1\nvar b = 2\n",
    "switch (x) {\ncase 1:\nf();\nbreak;\ndefault:\ng();\n}\n",
    "for (var i:int = 0; i < 3; i++) {\nf(i);\n}\n",
    "var a = 1;",
    "",
    "\n\n",
    "   \t  \n",
    "// only\n",
    "// only without newline",
    "/* c */",
    "/* multi\nline\ncomment */\nvar x = 1; /* tail */\n",
    "\u{FEFF}var a = 1;\n",
    "var s = \"a\\n\\t\\\"b\";\nvar r = /re\\/x/g;\n",
    "var x:XML = <a>\n  <b attr=\"v\">text\n  more</b>\n</a>;\n",
    "class C { function f() { return [1,\n2,\n3]; } }\n",
    "package p {\n[Bindable]\npublic class C {\n[Event(name=\"e\", type=\"E\")]\npublic var x:int;\n}\n}\n",
    "var x = a\n.b\n.c;\n",
    "if (a) { b(); } else if (c) {\nd();\n} else {\ne();\n}\n",
    "namespace ns = \"urn:x\";\nuse namespace ns;\nvar y = ns::thing::sub;\n",
    "try { f(); } catch (e:Error) { g(); } finally { h(); }\n",
    "var n = 1 .toString();\nvar m = ++i + j++;\n",
    "/*a*/var/*b*/x/*c*/=/*d*/1;\n",
    "package p { class C { var deep = { a: { b: {\nc: 1 } } }; } }\n",
];

fn option_sets() -> Vec<FormatOptions> {
    vec![
        FormatOptions::default(),
        FormatOptions {
            use_spaces: true,
            tab_size: 2,
            ..FormatOptions::default()
        },
        FormatOptions {
            use_spaces: true,
            tab_size: 8,
            ..FormatOptions::default()
        },
        FormatOptions {
            max_blank_lines: 0,
            ..FormatOptions::default()
        },
        FormatOptions {
            max_blank_lines: 4,
            ..FormatOptions::default()
        },
        FormatOptions {
            insert_final_newline: false,
            ..FormatOptions::default()
        },
    ]
}

#[test]
fn genco_formats_and_is_idempotent_on_corpus() {
    for opts in option_sets() {
        for src in CORPUS {
            let rendered = format_source(src, &opts)
                .unwrap_or_else(|e| panic!("{src:?} opts {opts:?} refused: {e}"));
            let again = format_source(&rendered, &opts).unwrap();
            assert_eq!(again, rendered, "genco not idempotent for {src:?}");
        }
    }
}

/// Refusal error strings pinned from the pre-retirement run
/// (parse-gate diagnostics were identical on both paths).
#[test]
fn refusals_pin_parse_gate_errors() {
    let cases: &[(&str, &str)] = &[
        (
            "package {",
            "2:1: Syntax error: expecting rightbrace before end of program.",
        ),
        ("/* unterminated", "1:1: /* found without matching */ ."),
        (
            "var a = ;",
            "1:9: Syntax error: expecting identifier before semicolon.",
        ),
        (
            "public var x:int;\n",
            "1:1: The public attribute can only be used inside a package.",
        ),
    ];
    for (src, expected) in cases {
        let err = format_source(src, &FormatOptions::default()).unwrap_err();
        assert_eq!(err.to_string(), *expected, "refusal for {src:?}");
    }
}
