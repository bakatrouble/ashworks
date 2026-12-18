//! Java-derived `StringUtils.formatString` behavior (swfmodel
//! util-probe slice) through the FXG RichText wrapper generator.
//!
//! Pre-migration (`format_string` port of `StringUtils.java:
//! 437-490`) the generated literal doubled a backslash except
//! before `u`. FLEX-232 migrated push literals to genco-as3
//! quoted strings, which always escape the backslash — the
//! AS3 string value then equals the source text (the old
//! single-`\u` form would be decoded or rejected by the AS
//! scanner). The tab arm (`\t` named escape) is unchanged
//! and pinned here alongside the `\u` behavior change.

use flex_media::fxg_text_wrappers;

fn only_wrapper(view: &str, class: &str) -> flex_media::FxgTextWrapper {
    let wrappers = fxg_text_wrappers(view.as_bytes(), "fxg.views", class);
    assert_eq!(wrappers.len(), 1, "wrappers: {wrappers:?}");
    wrappers.into_iter().next().unwrap()
}

fn rich_text_view(span_text: &str) -> String {
    format!(
        "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\">\
         <RichText><content><p><span>{span_text}</span></p></content></RichText></Graphic>"
    )
}

/// Post-migration (FLEX-232): a backslash before `u` doubles
/// like any other backslash, so the generated literal's AS3
/// value is the literal source text `\u0041` (genco-as3
/// quoted escaping), superseding the Java single-backslash
/// quirk the pre-migration `format_string` port kept.
#[test]
fn fxg_text_string_escapes_backslash_u_literally() {
    let wrapper = only_wrapper(&rich_text_view(r"a\u0041b"), "xu");
    assert!(
        wrapper.source.contains(r#"spanContent.push("a\\u0041b");"#),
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
