//! Java probe adaptations for `props-probe`: `OrderedProperties` load
//! semantics (`flex2/compiler/util/OrderedProperties.java`) over the exact
//! text its `store`/`escape` produces (`:421-445`, `:536-570`: only `\\`,
//! `\t`, `\n`, `\r` get named escapes and chars `< 20` or `> 127` become
//! `\uXXXX`; space/`=`/`:`/`#`/`!` are written raw).
//!
//! `store` itself, the copy constructor, and the `getProperties` /
//! `removeProperties` pattern API have no Rust equivalents (see
//! `docs/workflow/probe-adaptation.md`); the load side is
//! [`parse_properties`] (`adapters/i18n/props.rs`, port of
//! `load2`/`loadProperty`/`unescape`).

use flex_compiler_core::adapters::parse_properties;

#[test]
fn stored_forms_load_like_orderedproperties_round_trip() {
    // The probe's entries as `OrderedProperties.store` writes them, then
    // loaded back (`load2`/`loadProperty` `:322-507`). Three entries share
    // the key `key` once the first terminator (`=`, `:`, space) cuts the
    // stored key, so the last value wins at the first-seen position; the
    // entry whose stored value ends in `\\` is a line continuation in
    // `load2` (`:378`: a trailing backslash joins the next physical line
    // whatever precedes it), absorbing the tab entry into its value.
    let stored = [
        "plain=value",
        "key with spaces=spaced value",
        "key=equals=v=1",
        "key:colon=v:2",
        "key#hash=v#3",
        "key!bang=v!4",
        "uni\\u00E9key=caf\\u00E9 \\u4E2D\\u6587",
        "back\\\\slash=ends with \\\\",
        "tab\\tkey=tab\\tvalue",
        "new\\nline=line\\nbreak",
        "=empty key",
        "emptyval=",
        "prefix.one=1",
        "prefix.two=2",
        "other.three=3",
        "trailingspace = lead",
        "  leading=trail ",
    ]
    .join("\n")
        + "\n";
    let pairs = parse_properties(&stored);
    let got: Vec<(&str, &str)> = pairs
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    assert_eq!(
        got,
        vec![
            ("plain", "value"),
            // `key with spaces=…` stores key `key` + value `with spaces=…`,
            // then `key=equals=…` and finally `key:colon=v:2` overwrite it
            // (`loadProperty` keeps first-seen order, last value wins).
            ("key", "colon=v:2"),
            ("key#hash", "v#3"),
            ("key!bang", "v!4"),
            ("uni\u{00E9}key", "caf\u{00E9} \u{4E2D}\u{6587}"),
            // Continuation merge: stored `…ends with \\` drops its last
            // backslash and joins `tab\tkey=tab\tvalue`; unescaping turns
            // each `\t` pair into a tab.
            ("back\\slash", "ends with \tab\tkey=tab\tvalue"),
            ("new\nline", "line\nbreak"),
            ("", "empty key"),
            ("emptyval", ""),
            ("prefix.one", "1"),
            ("prefix.two", "2"),
            ("other.three", "3"),
            // Stored `trailingspace = lead`: the key terminator is the
            // space, the separator run eats `= `, and the value's leading
            // space is separator whitespace. Trailing value space is kept.
            ("trailingspace", "lead"),
            ("leading", "trail "),
        ]
    );
}

#[test]
fn first_terminator_splits_raw_separator_forms() {
    // `loadProperty` (`:445-482`): the key ends at the first unescaped
    // terminator in `=: \t`; a following `:`/`=` run is consumed as the
    // separator, anything else starts the value where it stands.
    let got = |text: &str| parse_properties(text);
    assert_eq!(
        got("key with spaces=spaced\n"),
        vec![("key".to_string(), "with spaces=spaced".to_string())]
    );
    assert_eq!(
        got("key:colon=v:2\n"),
        vec![("key".to_string(), "colon=v:2".to_string())]
    );
    assert_eq!(
        got("key=equals=v=1\n"),
        vec![("key".to_string(), "equals=v=1".to_string())]
    );
}

#[test]
fn duplicate_keys_keep_first_order_with_last_value() {
    // `loadProperty` (`:494-497`): a repeated key is not re-appended to the
    // ordered key list; the map put overwrites with the last value.
    assert_eq!(
        parse_properties("a=1\nb=2\na=3\n"),
        vec![
            ("a".to_string(), "3".to_string()),
            ("b".to_string(), "2".to_string()),
        ]
    );
}

#[test]
fn value_terminators_and_eof_continuation() {
    // Value scan stops at `\n`/`\r`/`\f` (`valterminators`, `:57`): the
    // rest of a form-feed-terminated line is dropped, the next line loads.
    assert_eq!(
        parse_properties("k=abc\u{000C}def\nk2=v2\n"),
        vec![
            ("k".to_string(), "abc".to_string()),
            ("k2".to_string(), "v2".to_string()),
        ]
    );
    // An escaped `\n` pair is value content, not a terminator (`unescape`).
    assert_eq!(
        parse_properties("k=line\\nbreak\nk2=v2\n"),
        vec![
            ("k".to_string(), "line\nbreak".to_string()),
            ("k2".to_string(), "v2".to_string()),
        ]
    );
    // A trailing backslash at EOF: `load2` drops it and the null
    // continuation line ends the logical line (`:378-393`).
    assert_eq!(
        parse_properties("k=one\\\n"),
        vec![("k".to_string(), "one".to_string())]
    );
}

#[test]
fn leading_whitespace_comments_skip_but_inner_hash_is_content() {
    // `load2` (`:352-368`): after skipping leading whitespace, `#`/`!`
    // lines are comments; the same chars inside a value are content.
    assert_eq!(
        parse_properties("  # comment\n  ! comment\nk=v # not comment\n"),
        vec![("k".to_string(), "v # not comment".to_string())]
    );
}
