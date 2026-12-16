//! `morphHintsList` parsing: Animate writes one
//! `<MorphHint startPoint endPoint key>` per hint on the frame
//! starting a shape tween; coordinates are decimal or `#` hex
//! fixed point in units of 256 twips (anicraft's reader, from
//! real Animate files).

use crate::xfl::{scratch, write_zip};
use flex_xfl::XflPackage;

const DOC: &str = r##"<?xml version="1.0" encoding="utf-8"?>
<DOMDocument xmlns="http://ns.adobe.com/xfl/2008/">
 <timelines><DOMTimeline name="Main Timeline"><layers>
  <DOMLayer name="Art"><frames>
   <DOMFrame index="0" duration="4" tweenType="shape">
    <morphHintsList>
     <MorphHint startPoint="#FFFFFB.FB, #0.84" endPoint="#29.D4, 4.76953125" key="0"/>
     <MorphHint startPoint="banana" endPoint="1, 2" key="1"/>
    </morphHintsList>
    <elements/>
   </DOMFrame>
  </frames></DOMLayer>
 </layers></DOMTimeline></timelines>
</DOMDocument>"##;

#[test]
fn morph_hints_parse_to_twips() {
    let dir = scratch("morph-hints-parse");
    let path = write_zip(&dir, &[("DOMDocument.xml", DOC.as_bytes())]);
    let package = XflPackage::open(&path).unwrap();
    let document = package.parse_document().unwrap();
    let frame = &document.timelines[0].layers[0].frames[0];
    assert!(frame.has_morph_hints);
    assert_eq!(frame.morph_hints.len(), 2);
    let first = &frame.morph_hints[0];
    // (-1029, 132) twips; (10708, 1221) twips.
    assert_eq!(first.start_point, Some((-1029.0, 132.0)));
    assert_eq!(first.end_point, Some((10708.0, 1221.0)));
    assert_eq!(first.key, "0");
    let second = &frame.morph_hints[1];
    assert_eq!(second.start_point, None, "malformed point stays None");
    assert_eq!(second.end_point, Some((256.0, 512.0)));
}
