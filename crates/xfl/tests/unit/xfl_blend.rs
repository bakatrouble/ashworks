//! `blendMode` attribute preservation on timeline elements:
//! authored on a `DOMSymbolInstance` it stays in the raw
//! attribute map (lowering in `flex-media` consumes it); absent
//! attributes stay absent (no invented default).

use super::xfl::{scratch, write_zip};
use flex_xfl::{ElementKind, XflPackage};

fn blended_instance(name: &str, blend_attr: &str) -> flex_xfl::TimelineElement {
    let doc = format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
 <DOMDocument xmlns="http://ns.adobe.com/xfl/2008/2008">
  <timelines><DOMTimeline name="Main Timeline"><layers>
   <DOMLayer name="L"><frames><DOMFrame index="0"><elements>
    <DOMSymbolInstance libraryItemName="Inner" name="inst"{blend_attr}/>
   </elements></DOMFrame></frames></DOMLayer>
  </layers></DOMTimeline></timelines>
 </DOMDocument>"#
    );
    let dir = scratch(name);
    let path = write_zip(&dir, &[("DOMDocument.xml", doc.as_bytes())]);
    let pkg = XflPackage::open(&path).unwrap();
    let parsed = pkg.parse_document().unwrap();
    let element = parsed.timelines[0].layers[0].frames[0].elements[0].clone();
    assert_eq!(element.kind, ElementKind::SymbolInstance);
    element
}

#[test]
fn blend_mode_attr_preserved_raw() {
    let instance = blended_instance("blend-mode-authored", r#" blendMode="multiply""#);
    assert_eq!(
        instance.raw_attrs.get("blendMode").map(String::as_str),
        Some("multiply")
    );
}

#[test]
fn blend_mode_absent_stays_absent() {
    let instance = blended_instance("blend-mode-absent", "");
    assert!(!instance.raw_attrs.contains_key("blendMode"));
}

#[test]
fn cache_and_loop_attrs_preserved_raw() {
    // flex-xfl preserves cacheAsBitmap/loopMode/firstFrame in
    // the raw attribute map (lowering consumes or gates them).
    let instance = blended_instance(
        "cache-loop-authored",
        r#" cacheAsBitmap="true" loopMode="play once" firstFrame="3""#,
    );
    assert_eq!(
        instance.raw_attrs.get("cacheAsBitmap").map(String::as_str),
        Some("true")
    );
    assert_eq!(
        instance.raw_attrs.get("loopMode").map(String::as_str),
        Some("play once")
    );
    assert_eq!(
        instance.raw_attrs.get("firstFrame").map(String::as_str),
        Some("3")
    );
}

#[test]
fn reverse_and_last_frame_attrs_preserved_raw() {
    // Parser truth for the unevidenced graphic-loop forms:
    // loop/loopType values and lastFrame reach lowering
    // verbatim (no normalization or dropping in flex-xfl);
    // flex-media gates them there.
    let instance = blended_instance(
        "reverse-lastframe-authored",
        r#" loop="reverse loop" loopType="ping-pong" lastFrame="2" firstFrame="1""#,
    );
    assert_eq!(
        instance.raw_attrs.get("loop").map(String::as_str),
        Some("reverse loop")
    );
    assert_eq!(
        instance.raw_attrs.get("loopType").map(String::as_str),
        Some("ping-pong")
    );
    assert_eq!(
        instance.raw_attrs.get("lastFrame").map(String::as_str),
        Some("2")
    );
    assert_eq!(
        instance.raw_attrs.get("firstFrame").map(String::as_str),
        Some("1")
    );
}
