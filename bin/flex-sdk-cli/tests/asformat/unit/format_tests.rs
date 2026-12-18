//! Formatter behaviour on hand-written samples: exact expected
//! output plus idempotency (`format(format(x)) == format(x)`) on
//! every sample.

use flex_sdk_cli::asformat::{FormatError, FormatOptions, Semicolons, format_source, is_formatted};

fn fmt(src: &str) -> String {
    format_source(src, &FormatOptions::default()).unwrap()
}

fn assert_stable(src: &str) -> String {
    let once = fmt(src);
    assert_eq!(fmt(&once), once, "not idempotent for {src:?}");
    once
}

#[test]
fn indents_by_brace_depth() {
    let src = "package p{\npublic class C{\npublic function f():void{\nx=1;\n}\n}\n}\n";
    assert_eq!(
        assert_stable(src),
        "package p {\n\tpublic class C {\n\t\tpublic function f(): void {\n\t\t\tx = 1;\n\t\t}\n\t}\n}\n"
    );
}

#[test]
fn comments_keep_their_line_and_block_interiors_verbatim() {
    let src = "// head\npackage p {\n// own line\npublic var x:int = 1; // trail\n/* block\n   kept  */\npublic var y:int = 2;\n}\n";
    assert_eq!(
        assert_stable(src),
        "// head\npackage p {\n\t// own line\n\tpublic var x: int = 1; // trail\n\t/* block\n   kept  */\n\tpublic var y: int = 2;\n}\n"
    );
}

#[test]
fn blank_lines_are_capped_and_leading_ones_dropped() {
    assert_eq!(
        assert_stable("var a = 1;\n\n\n\n\nvar b = 2;\n"),
        "var a = 1;\n\n\nvar b = 2;\n"
    );
    assert_eq!(assert_stable("\n\nvar a = 1;\n"), "var a = 1;\n");
    let strict = FormatOptions {
        max_blank_lines: 0,
        ..FormatOptions::default()
    };
    assert_eq!(
        format_source("var a = 1;\n\n\nvar b = 2;\n", &strict).unwrap(),
        "var a = 1;\nvar b = 2;\n"
    );
}

#[test]
fn crlf_becomes_lf() {
    assert_eq!(
        assert_stable("package p {\r\nvar x:int=1;\r\n}\r\n"),
        "package p {\n\tvar x: int = 1;\n}\n"
    );
}

#[test]
fn same_line_spacing_collapses_without_merging_tokens() {
    // No line is joined or split; runs collapse to one space or none.
    let src = "var a:int=1+2*3;var b=a[0];f( a ,b );x.y::z;var c=!flag;var d=a+-b;\n";
    assert_eq!(
        assert_stable(src),
        "var a: int = 1 + 2 * 3; var b = a[0]; f(a, b); x.y::z; var c = !flag; var d = a + - b;\n"
    );
    let objects = "var o:Object = {a:1,b:2};\n";
    assert_eq!(assert_stable(objects), "var o: Object = { a: 1, b: 2 };\n");
}

#[test]
fn asi_newlines_gain_semicolons_by_default() {
    // FU16: the default semicolons mode is Royale's INSERT —
    // missing terminators gain `;` at the grammar sites, but
    // lines are never joined (`return<newline>x` stays a bare
    // return plus a statement). IGNORE preserves verbatim.
    let src = "function f():void{\nreturn\nx;\n}\n";
    assert_eq!(
        assert_stable(src),
        "function f(): void {\n\treturn;\n\tx;\n}\n"
    );
    assert_eq!(
        assert_stable("var a = 1\nvar b = 2\n"),
        "var a = 1;\nvar b = 2;\n"
    );
    let ignore = FormatOptions {
        semicolons: Semicolons::Ignore,
        ..FormatOptions::default()
    };
    assert_eq!(
        format_source("var a = 1\nvar b = 2\n", &ignore).unwrap(),
        "var a = 1\nvar b = 2\n"
    );
}

#[test]
fn switch_case_lines_sit_at_switch_depth() {
    let src = "switch (x) {\ncase 1:\nf();\nbreak;\ndefault:\ng();\n}\n";
    assert_eq!(
        assert_stable(src),
        "switch (x) {\n\tcase 1:\n\tf();\n\tbreak;\n\tdefault:\n\tg();\n}\n"
    );
}

#[test]
fn for_loop_semicolons_and_postfix_stay_hugged() {
    let src = "for (var i:int = 0; i < 3; i++) {\nf(i);\n}\n";
    assert_eq!(
        assert_stable(src),
        "for (var i: int = 0; i < 3; i++) {\n\tf(i);\n}\n"
    );
}

#[test]
fn spaces_option_indents_with_spaces() {
    let opts = FormatOptions {
        use_spaces: true,
        tab_size: 2,
        ..FormatOptions::default()
    };
    let src = "package p{\nvar x:int=1;\n}\n";
    assert_eq!(
        format_source(src, &opts).unwrap(),
        "package p {\n  var x: int = 1;\n}\n"
    );
}

#[test]
fn final_newline_and_empty_inputs() {
    let bare = FormatOptions {
        insert_final_newline: false,
        ..FormatOptions::default()
    };
    assert_eq!(format_source("var a = 1;", &bare).unwrap(), "var a = 1;");
    assert_eq!(fmt("var a = 1;"), "var a = 1;\n");
    assert_eq!(fmt(""), "");
    assert_eq!(fmt("\n\n"), "\n");
    assert_eq!(fmt("// only\n"), "// only\n");
    assert_eq!(fmt("/* c */"), "/* c */\n");
    assert!(is_formatted("var a = 1;\n", &FormatOptions::default()).unwrap());
    assert!(!is_formatted("var a=1;\n", &FormatOptions::default()).unwrap());
}

#[test]
fn bom_is_preserved_verbatim() {
    assert_eq!(
        assert_stable("\u{FEFF}var a = 1;\n"),
        "\u{FEFF}var a = 1;\n"
    );
}

#[test]
fn unparseable_input_is_refused_with_the_parse_diagnostic() {
    // Syntax, string-lex, and comment-lex failures all surface as
    // the `parse()` diagnostic (the gate maps lex errors the same
    // way `parse_with_defines` does).
    for src in [
        "package {\n",
        "var s = \"abc;\n",
        "var a = 1; /* never closed\n",
    ] {
        let err = format_source(src, &FormatOptions::default()).unwrap_err();
        assert!(matches!(err, FormatError::Parse(_)), "{src:?}: {err:?}");
    }
}
