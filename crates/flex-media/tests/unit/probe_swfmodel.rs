//! Java-derived `StringUtils.formatString` behavior (swfmodel
//! util-probe slice) through the FXG RichText wrapper generator.
//!
//! Java reference (`StringUtils.java:437-490`): the result is a
//! double-quoted AS string literal; `\b \t \n \f \r` and `\"`
//! use named escapes, a backslash is doubled *except* before
//! `u` (left single, so `\uXXXX` in the source text stays a
//! unicode escape), and any other control character becomes
//! `\x<decimal>X`. The flex-media port (`fxg/text.rs`
//! `format_string`) keeps the Java rule verbatim — unlike
//! `flex-compiler-core`'s `escape_as_string`, which deliberately
//! doubles the backslash before `u` to preserve property values
//! (pinned in its `i18n_escaping` tests). The quote/backslash
//! arm is already pinned in `fxg_text.rs`; the `\u` arm and the
//! tab arm are pinned here. (Literal control bytes other than
//! tab cannot appear in XML text, so the `\x<N>X` arm has no
//! XML-reachable consumer input.)

use flex_media::fxg_text_wrappers_with_seed;

fn only_wrapper(view: &str, class: &str) -> flex_media::FxgTextWrapper {
    let wrappers = fxg_text_wrappers_with_seed(view.as_bytes(), "fxg.views", class, 42);
    assert_eq!(wrappers.len(), 1, "wrappers: {wrappers:?}");
    wrappers.into_iter().next().unwrap()
}

fn rich_text_view(span_text: &str) -> String {
    format!(
        "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\">\
         <RichText><content><p><span>{span_text}</span></p></content></RichText></Graphic>"
    )
}

/// A backslash before `u` stays single in the generated literal
/// (`StringUtils.java:445-453`): the six source characters
/// `\u0041` are emitted as-is inside the quotes, where the AS
/// scanner will decode them — the Java behavior, quirk included.
#[test]
fn fxg_text_format_string_keeps_backslash_u_single() {
    let wrapper = only_wrapper(&rich_text_view(r"a\u0041b"), "xu");
    assert!(
        wrapper.source.contains(r#"spanContent.push("a\u0041b");"#),
        "{}",
        wrapper.source
    );
    // A backslash before any other character doubles.
    let wrapper = only_wrapper(&rich_text_view(r"a\nb"), "xn");
    assert!(
        wrapper.source.contains(r#"spanContent.push("a\\nb");"#),
        "{}",
        wrapper.source
    );
}

/// A literal tab in the span text becomes the two-character
/// `\t` escape in the generated literal (`StringUtils.java:
/// 460-461`), not a raw tab byte.
#[test]
fn fxg_text_format_string_escapes_tab() {
    let wrapper = only_wrapper(&rich_text_view("a\tb"), "xt");
    assert!(
        wrapper.source.contains(r#"spanContent.push("a\tb");"#),
        "{}",
        wrapper.source
    );
    assert!(
        !wrapper.source.contains("a\tb"),
        "raw tab leaked into generated source:\n{}",
        wrapper.source
    );
}
