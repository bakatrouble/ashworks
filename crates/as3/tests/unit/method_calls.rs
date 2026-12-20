//! `flex_as3::method_calls` strict-method wording (public API only).

use flex_as3::method_calls::{
    MethodTable, parse_trailer, position_trailer, render_block, undefined_method_plain,
    undefined_method_through,
};

#[test]
fn plain_message_matches_1180() {
    assert_eq!(
        undefined_method_plain("assertEquals"),
        "Call to a possibly undefined method assertEquals."
    );
}

#[test]
fn through_message_matches_1061() {
    assert_eq!(
        undefined_method_through("missing", "T"),
        "Call to a possibly undefined method missing through a reference with static type T."
    );
}

#[test]
fn table_defines_and_checks() {
    let table = MethodTable::new("T", ["run".to_string(), "_f".to_string()]);
    assert!(table.check_call("run").is_none());
    // Fields count as callable slots.
    assert!(table.check_call("_f").is_none());
    assert_eq!(
        table.check_call("missing"),
        Some(
            "Call to a possibly undefined method missing through a reference with static type T."
                .to_string()
        )
    );
}

#[test]
fn trailer_round_trips() {
    let msg = format!(
        "{}{}",
        undefined_method_plain("f"),
        position_trailer(386, 13)
    );
    let (head, line, col) = parse_trailer(&msg).expect("trailer");
    assert_eq!(head, "Call to a possibly undefined method f.");
    assert_eq!((line, col), (386, 13));
    assert!(parse_trailer("plain message").is_none());
    assert!(parse_trailer("unresolved import `a.b`").is_none());
}

#[test]
fn block_renders_header_excerpt_and_caret() {
    // General block contract (see `render_block` docs), asserted on
    // synthetic inputs rather than one frozen blessed block: a header
    // line derived from the arguments, a blank line, the excerpt
    // verbatim, and a caret line pointing at column `col`.
    for (target, line, col, excerpt) in [
        ("Example.as", 7u32, 5u32, "    boom();"),
        ("Other_File.as", 42, 1, "call();"),
        (
            "Some/Path/File.as",
            386,
            13,
            "            assertEquals(\"x\", -1, y);",
        ),
    ] {
        let msg = "Call to a possibly undefined method boom.";
        let block = render_block(target, line, col, msg, excerpt);
        let lines: Vec<&str> = block.lines().collect();
        assert_eq!(lines.len(), 4, "header/blank/excerpt/caret: {block:?}");
        assert_eq!(
            lines[0],
            format!("{target}({line}): col: {col} Error: {msg}"),
            "{block:?}"
        );
        assert_eq!(lines[1], "", "{block:?}");
        assert_eq!(lines[2], excerpt, "{block:?}");
        let caret = lines[3];
        assert_eq!(
            caret.len(),
            col as usize,
            "caret under col {col}: {block:?}"
        );
        assert!(
            caret.ends_with('^') && caret[..caret.len() - 1].bytes().all(|b| b == b' '),
            "caret is padding + '^': {block:?}"
        );
        assert!(!block.ends_with('\n'), "no trailing blank line: {block:?}");
    }
}
