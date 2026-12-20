//! Document builder helpers.

use ash_doc_ir::{Doc, RenderOptions};

fn render(doc: &Doc) -> String {
    doc.render(&RenderOptions::default())
}

#[test]
fn join_interleaves_separator() {
    let doc = Doc::join(
        &Doc::text(","),
        [Doc::text("a"), Doc::text("b"), Doc::text("c")],
    );
    assert_eq!(render(&doc), "a,b,c");
    let empty = Doc::join(&Doc::text(","), Vec::<Doc>::new());
    assert_eq!(render(&empty), "");
}

#[test]
fn is_empty_covers_containers() {
    assert!(Doc::empty().is_empty());
    assert!(Doc::text("").is_empty());
    assert!(Doc::concat([Doc::empty(), Doc::text("")]).is_empty());
    assert!(Doc::indent(Doc::empty()).is_empty());
    assert!(!Doc::text("x").is_empty());
    assert!(!Doc::line().is_empty());
    assert!(!Doc::hardline().is_empty());
}

#[test]
fn from_str_builds_text() {
    let doc: Doc = "hi".into();
    assert_eq!(render(&doc), "hi");
}

#[test]
fn blank_line_is_two_hard_breaks() {
    let doc = Doc::concat([Doc::text("a"), Doc::blank_line(), Doc::text("b")]);
    assert_eq!(render(&doc), "a\n\nb");
}
