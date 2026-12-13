//! Recursion depth-guard regression tests (Slice B audit):
//! folder-layer, `DOMGroup`-member, and library-folder nesting
//! beyond the parse cap must error (`XflError::Parse`), never
//! stack-overflow. Pre-fix measured overflows: element nesting
//! at depth 1000, layer/folder nesting at depth 5000 (debug
//! test thread). Moderate nesting still parses.

use std::fmt::Write as _;

fn layer_doc(depth: usize) -> String {
    let mut s = String::from("<DOMDocument><timelines><DOMTimeline name=\"M\"><layers>");
    for i in 0..depth {
        let _ = write!(s, "<DOMLayer name=\"f{i}\" layerType=\"folder\"><layers>");
    }
    s.push_str(
        "<DOMLayer name=\"leaf\"><frames><DOMFrame index=\"0\" duration=\"1\"/></frames></DOMLayer>",
    );
    for _ in 0..depth {
        s.push_str("</layers></DOMLayer>");
    }
    s.push_str("</layers></DOMTimeline></timelines></DOMDocument>");
    s
}

fn group_doc(depth: usize) -> String {
    let mut s = String::from(
        "<DOMDocument><timelines><DOMTimeline name=\"M\"><layers><DOMLayer name=\"L\"><frames><DOMFrame index=\"0\" duration=\"1\"><elements>",
    );
    for _ in 0..depth {
        s.push_str("<DOMGroup><members>");
    }
    s.push_str("<DOMShape/>");
    for _ in 0..depth {
        s.push_str("</members></DOMGroup>");
    }
    s.push_str("</elements></DOMFrame></frames></DOMLayer></layers></DOMTimeline></timelines></DOMDocument>");
    s
}

fn folder_doc(depth: usize) -> String {
    let mut s = String::from("<DOMDocument><folders>");
    for i in 0..depth {
        let _ = write!(s, "<DOMFolderItem name=\"f{i}\">");
    }
    for _ in 0..depth {
        s.push_str("</DOMFolderItem>");
    }
    s.push_str("</folders></DOMDocument>");
    s
}

#[test]
fn deep_layer_nesting_errors() {
    let err = flex_xfl::parse_document(&layer_doc(1000), "DOMDocument.xml")
        .expect_err("1000-deep folder layers must error, not overflow");
    assert!(err.to_string().contains("layer nesting"), "{err}");
}

#[test]
fn deep_group_nesting_errors() {
    let err = flex_xfl::parse_document(&group_doc(1000), "DOMDocument.xml")
        .expect_err("1000-deep groups must error, not overflow");
    assert!(err.to_string().contains("element nesting"), "{err}");
}

#[test]
fn deep_folder_nesting_errors() {
    let err = flex_xfl::parse_document(&folder_doc(1000), "DOMDocument.xml")
        .expect_err("1000-deep library folders must error, not overflow");
    assert!(err.to_string().contains("folder nesting"), "{err}");
}

#[test]
fn moderate_nesting_parses() {
    let doc = flex_xfl::parse_document(&layer_doc(10), "DOMDocument.xml").unwrap();
    let mut n = 0usize;
    let mut cur = &doc.timelines[0].layers[0];
    loop {
        n += 1;
        if cur.children.is_empty() {
            break;
        }
        cur = &cur.children[0];
    }
    assert_eq!(n, 11);

    let doc = flex_xfl::parse_document(&group_doc(10), "DOMDocument.xml").unwrap();
    let mut n = 0usize;
    let mut cur = &doc.timelines[0].layers[0].frames[0].elements[0];
    loop {
        n += 1;
        if cur.members.is_empty() {
            break;
        }
        cur = &cur.members[0];
    }
    assert_eq!(n, 11);

    let doc = flex_xfl::parse_document(&folder_doc(10), "DOMDocument.xml").unwrap();
    let mut n = 0usize;
    let mut cur = &doc.folders[0];
    loop {
        n += 1;
        if cur.children.is_empty() {
            break;
        }
        cur = &cur.children[0];
    }
    assert_eq!(n, 10);
}
