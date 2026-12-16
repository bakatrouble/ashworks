//! Differential tests: genco lowering (`format_source`) vs the
//! legacy string writer (`format_source_legacy`) must agree
//! byte-for-byte across the corpus and option matrix. Any
//! divergence here blocks the migrated subset (see
//! `docs/workflow/formatter-linter.md`).

use asformat_cli::{FormatOptions, format_source, format_source_legacy};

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
fn genco_matches_legacy_on_corpus() {
    for opts in option_sets() {
        for src in CORPUS {
            let genco = format_source(src, &opts);
            let legacy = format_source_legacy(src, &opts);
            // Parse-gate refusals must also agree exactly.
            assert_eq!(
                genco.as_deref().map_err(std::string::ToString::to_string),
                legacy.as_deref().map_err(std::string::ToString::to_string),
                "divergence for {src:?} opts {opts:?}"
            );
            let genco = genco.unwrap();
            // Idempotency through the genco path, as legacy had.
            let again = format_source(&genco, &opts).unwrap();
            assert_eq!(again, genco, "genco not idempotent for {src:?}");
        }
    }
}
