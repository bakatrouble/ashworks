//! `collapse_debug` presentation rules (FLEX-326): scalar pretty-
//! Debug blocks join onto one line; anything else is verbatim.

use golden_harness::stage_snapshot::{collapse_debug, render_tokens};

#[test]
fn collapses_span_symbol_and_small_struct_blocks() {
    let pretty = "\
Span {
    offset: 17,
    len: 5,
    line: 2,
    column: 8,
}
Symbol(
    \"Sprite\",
)
QName {
    package: \"flash.display\",
    name: \"Sprite\",
}
";
    assert_eq!(
        collapse_debug(pretty),
        "Span { offset: 17, len: 5, line: 2, column: 8 }\n\
         Symbol(\"Sprite\")\n\
         QName { package: \"flash.display\", name: \"Sprite\" }\n"
    );
}

#[test]
fn collapses_nested_blocks_bottom_up() {
    let pretty = "\
last_dot: Some(
    Span {
        offset: 30,
        len: 1,
        line: 2,
        column: 21,
    },
),
words: [
    1,
    2,
],
";
    assert_eq!(
        collapse_debug(pretty),
        "last_dot: Some(Span { offset: 30, len: 1, line: 2, column: 21 }),\n\
         words: [1, 2],\n"
    );
}

#[test]
fn leaves_non_scalar_blocks_expanded() {
    // Interior line with an unbalanced bracket (here a string
    // holding `{`) keeps its block expanded — safe fallback.
    let pretty = "\
Stmt {
    kind: Str(
        \"{\",
    ),
}
";
    assert_eq!(collapse_debug(pretty), pretty);
}

#[test]
fn token_literals_render_resolved_against_source() {
    // FLEX-331 made literal payloads span-carried; the tokens tier
    // resolves them against the source and keeps the pre-FLEX-331
    // Debug shapes, so blessed goldens do not move.
    let out = render_tokens("var r = /ab+c/gi; var s = \"x\\n\"; var n = 42;");
    assert!(
        out.contains("Regex { pattern: \"ab+c\", flags: \"gi\" }"),
        "{out}"
    );
    assert!(out.contains("Str(\"x\\n\")"), "{out}");
    assert!(out.contains("Number(\"42\")"), "{out}");
}

#[test]
fn collapses_idempotently() {
    let pretty = "\
Span {
    offset: 1,
    len: 2,
    line: 3,
    column: 4,
}
";
    let once = collapse_debug(pretty);
    assert_eq!(collapse_debug(&once), once);
}
