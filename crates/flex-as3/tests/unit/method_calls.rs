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
fn block_matches_blessed_shape() {
    // Blessed `listcollectionview-sort` line 386 block, byte-exact.
    let block = render_block(
        "ListCollectionView_Sort_Tests.as",
        386,
        13,
        "Call to a possibly undefined method assertEquals.",
        "            assertEquals(\"the item should have been removed from the list\", -1, indexOfRemovedItem);",
    );
    assert_eq!(
        block,
        "ListCollectionView_Sort_Tests.as(386): col: 13 Error: Call to a possibly undefined method assertEquals.\n\n            assertEquals(\"the item should have been removed from the list\", -1, indexOfRemovedItem);\n            ^"
    );
}
