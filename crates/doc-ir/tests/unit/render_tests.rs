//! Width-aware rendering: groups, fill, indent, flat alternatives.

use ash_doc_ir::{Doc, RenderOptions};

fn opts(width: usize) -> RenderOptions {
    RenderOptions {
        max_width: width,
        ..RenderOptions::default()
    }
}

fn call_like() -> Doc {
    // f(aaaa, bbbbbbbbbbbb) at width comfortably beyond the first arg.
    let args = Doc::fill(
        Doc::concat([Doc::text(","), Doc::line()]),
        [Doc::text("aaaa"), Doc::text("bbbbbbbbbbbb")],
    );
    Doc::group(Doc::concat([
        Doc::text("f("),
        Doc::indent(Doc::concat([Doc::soft_line(), args])),
        Doc::soft_line(),
        Doc::text(")"),
    ]))
}

#[test]
fn short_group_stays_flat() {
    let doc = call_like();
    assert_eq!(doc.render(&opts(80)), "f(aaaa, bbbbbbbbbbbb)");
}

#[test]
fn long_group_breaks_all_separators() {
    // The whole call exceeds 12 columns flat; the group breaks its
    // softlines and the fill separator takes its broken branch
    // for the first part, keeping the second part on its own line.
    let doc = call_like();
    let out = doc.render(&opts(12));
    assert_eq!(out, "f(\n    aaaa,\n    bbbbbbbbbbbb\n)");
}

#[test]
fn group_fit_includes_following_text() {
    // The group alone fits in 8 columns, but the following text on
    // the same line pushes past it, so the group breaks.
    let doc = Doc::concat([
        Doc::group(Doc::concat([Doc::text("a"), Doc::line(), Doc::text("b")])),
        Doc::text(" ccccc"),
    ]);
    assert_eq!(doc.render(&opts(8)), "a\nb ccccc");
    assert_eq!(doc.render(&opts(9)), "a b ccccc");
}

#[test]
fn fill_breaks_per_part() {
    // First part overflows the line with the second behind it; the
    // second part fits on the fresh line and stays after its comma
    // on that same line.
    let doc = Doc::concat([
        Doc::text("x = "),
        Doc::fill(
            Doc::concat([Doc::text(","), Doc::line()]),
            [Doc::text("aaaaaaaaaaaa"), Doc::text("bb")],
        ),
    ]);
    assert_eq!(doc.render(&opts(16)), "x = aaaaaaaaaaaa,\nbb");
    assert_eq!(doc.render(&opts(80)), "x = aaaaaaaaaaaa, bb");
}

#[test]
fn flat_alt_follows_mode() {
    let doc = Doc::group(Doc::concat([
        Doc::text("a"),
        Doc::flat_alt(Doc::text(":"), Doc::hardline()),
        Doc::text("b"),
    ]));
    assert_eq!(doc.render(&opts(80)), "a:b");
    assert_eq!(doc.render(&opts(2)), "a\nb");
}

#[test]
fn tabs_indent_with_tabs() {
    let doc = Doc::concat([
        Doc::text("{"),
        Doc::indent(Doc::concat([Doc::hardline(), Doc::text("x")])),
    ]);
    let options = RenderOptions {
        use_tabs: true,
        ..RenderOptions::default()
    };
    assert_eq!(doc.render(&options), "{\n\tx");
}

#[test]
fn custom_newline_text() {
    let doc = Doc::concat([Doc::text("a"), Doc::hardline(), Doc::text("b")]);
    let options = RenderOptions {
        newline: "\r\n".to_string(),
        ..RenderOptions::default()
    };
    assert_eq!(doc.render(&options), "a\r\nb");
}

#[test]
fn blank_lines_have_no_trailing_indent() {
    let doc = Doc::concat([
        Doc::text("a"),
        Doc::hardline(),
        Doc::indent(Doc::concat([
            Doc::hardline(),
            Doc::text("b"),
            Doc::hardline(),
        ])),
        Doc::text("c"),
    ]);
    let out = doc.render(&RenderOptions::default());
    assert_eq!(out, "a\n\n    b\n    c");
    assert!(!out.contains(" \n"), "trailing whitespace in {out:?}");
}

#[test]
fn trailing_hardline_leaves_no_indent() {
    let doc = Doc::indent(Doc::concat([Doc::text("a"), Doc::hardline()]));
    assert_eq!(doc.render(&RenderOptions::default()), "a\n");
}

#[test]
fn nested_groups_decide_independently() {
    // Outer group breaks (a long second operand); the inner call
    // group fits on the continuation line and stays flat.
    let doc = Doc::group(Doc::indent(Doc::concat([
        Doc::text("aaaaaaaaaaaaaaaaaaaa"),
        Doc::line(),
        Doc::text("g(x)"),
    ])));
    let out = doc.render(&opts(16));
    assert_eq!(out, "aaaaaaaaaaaaaaaaaaaa\n    g(x)");
}

#[test]
fn unlimited_width_never_breaks_groups() {
    let doc = call_like();
    let options = RenderOptions {
        max_width: usize::MAX,
        ..RenderOptions::default()
    };
    assert_eq!(doc.render(&options), "f(aaaa, bbbbbbbbbbbb)");
}

#[test]
fn multiline_text_resets_column() {
    // The raw text ends mid-line at column 2; a following flat
    // group of width 3 fits a width-5 budget but not width 4.
    let doc = Doc::concat([
        Doc::text("line1\nab"),
        Doc::group(Doc::concat([Doc::text("c"), Doc::line(), Doc::text("d")])),
    ]);
    assert_eq!(doc.render(&opts(5)), "line1\nabc d");
    assert_eq!(doc.render(&opts(4)), "line1\nabc\nd");
}
