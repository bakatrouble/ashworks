//! Trivia re-attachment: leading line comments and blank lines,
//! same-line trailing comments at list ends, mid-line block
//! splices, and the no-trivia printer dropping comments.

use ash_print::as2::{PrintOptions, print_document};

use crate::as2::support::{assert_roundtrip, assert_roundtrip_with, parse_with_trivia, print_with};

#[test]
fn leading_line_comments_preserved() {
    let src = "// hello\nvar a = 1;\n// world\nvar b = 2;\n";
    let printed = print_with(src, &PrintOptions::default());
    assert!(
        printed.contains("// hello\nvar a = 1;"),
        "printed:\n{printed}"
    );
    assert!(
        printed.contains("// world\nvar b = 2;"),
        "printed:\n{printed}"
    );
    assert_roundtrip(src);
}

#[test]
fn doc_comments_preserved() {
    let src = "/// doc line\nvar a = 1;\n";
    let printed = print_with(src, &PrintOptions::default());
    assert!(
        printed.contains("/// doc line\nvar a = 1;"),
        "printed:\n{printed}"
    );
    assert_roundtrip(src);
}

#[test]
fn line_comment_spacing_option() {
    let src = "//nospace\nvar a = 1;\n";
    assert!(print_with(src, &PrintOptions::default()).contains("// nospace\n"));
    let tight = PrintOptions {
        insert_space_line_comment: false,
        ..PrintOptions::default()
    };
    assert!(print_with(src, &tight).contains("//nospace\n"));
    assert_roundtrip_with(src, &tight);
}

#[test]
fn blank_lines_preserved_and_capped() {
    let src = "var a = 1;\n\nvar b = 2;\n";
    assert_eq!(
        print_with(src, &PrintOptions::default()),
        "var a = 1;\n\nvar b = 2;\n"
    );
    let many = "var a = 1;\n\n\n\n\nvar b = 2;\n";
    assert_eq!(
        print_with(many, &PrintOptions::default()),
        "var a = 1;\n\n\nvar b = 2;\n"
    );
    let none = PrintOptions {
        max_preserve_new_lines: 0,
        ..PrintOptions::default()
    };
    assert_eq!(print_with(many, &none), "var a = 1;\nvar b = 2;\n");
    assert_roundtrip(src);
    assert_roundtrip(many);
}

#[test]
fn same_line_block_before_statement_rides_inline() {
    // A block comment captured in the gap before `var b` prints
    // on b's line (a following newline token would move it to
    // the pre-newline gap on reparse and lose it).
    let src = "var a = 1; /* trail */\nvar b = 2;\n";
    let printed = print_with(src, &PrintOptions::default());
    assert!(
        printed.contains("/* trail */ var b = 2;"),
        "printed:\n{printed}"
    );
    assert_roundtrip(src);
}

#[test]
fn trailing_comment_at_list_end_stays_on_line() {
    let src = "{ f(); } /* trail */\n";
    let printed = print_with(src, &PrintOptions::default());
    assert!(printed.contains("} /* trail */\n"), "printed:\n{printed}");
    assert_roundtrip(src);
    let src = "{ f(); } // trail\n";
    let printed = print_with(src, &PrintOptions::default());
    assert!(printed.contains("} // trail\n"), "printed:\n{printed}");
    assert_roundtrip(src);
}

#[test]
fn midline_block_comments_splice() {
    for src in [
        "var a = /* before value */ 1;\n",
        "test(/* before arg */ a, b);\n",
        "var /* between keyword and name */ c = 1;\n",
    ] {
        let printed = print_with(src, &PrintOptions::default());
        assert!(printed.contains("/*"), "comment lost:\n{printed}");
        assert_roundtrip(src);
    }
}

#[test]
fn block_comment_inside_function_body() {
    let src = "function f() { /* inside */ trace(1); }\n";
    let printed = print_with(src, &PrintOptions::default());
    assert!(
        printed.contains("/* inside */ trace(1);"),
        "printed:\n{printed}"
    );
    assert_roundtrip(src);
}

#[test]
fn no_trivia_printer_drops_comments() {
    let src = "// gone\nvar a = 1; /* also gone */\n";
    let (document, _trivia) = parse_with_trivia(src).unwrap();
    let printed = print_document(&document, &PrintOptions::default());
    assert_eq!(printed, "var a = 1;\n");
}
