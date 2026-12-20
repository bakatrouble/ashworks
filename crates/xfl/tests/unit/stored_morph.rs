//! Stored `<MorphShape>` parsing: Animate writes the
//! computed shape tween (segments pairing start/end curves)
//! on the starting keyframe; points use the morph-hint
//! number form. The parse is preserved on the frame;
//! publish ignores it (computed from keyframes — see the
//! flex-media equivalence pin).

use crate::xfl::{scratch, write_zip};
use flex_xfl::XflPackage;

const DOC: &str = r##"<?xml version="1.0" encoding="utf-8"?>
<DOMDocument xmlns="http://ns.adobe.com/xfl/2008/">
 <timelines><DOMTimeline name="Main Timeline"><layers>
  <DOMLayer name="Art"><frames>
   <DOMFrame index="0" duration="4" tweenType="shape">
    <MorphShape acceleration="25" mappingType="distributive">
     <morphSegments>
      <MorphSegment startPointA="#1.0, 0" startPointB="2000, 0" strokeIndex1="-1" strokeIndex2="2" fillIndex1="-1" fillIndex2="1">
       <MorphCurves controlPointA="#2.0, #0.80" anchorPointA="100, 200" controlPointB="300, 400" anchorPointB="#3.0, 0" isLine="false"/>
       <MorphCurves controlPointA="0, 0" anchorPointA="0, 0" controlPointB="0, 0" anchorPointB="0, 0" isLine="true"/>
      </MorphSegment>
      <MorphSegment startPointA="banana" startPointB="1, 2" fillIndex1="0" fillIndex2="0"/>
     </morphSegments>
     <morphHintsList><MorphHint startPoint="1, 1" endPoint="2, 2" key="0"/></morphHintsList>
    </MorphShape>
    <elements/>
   </DOMFrame>
   <DOMFrame index="4">
    <elements/>
   </DOMFrame>
  </frames></DOMLayer>
 </layers></DOMTimeline></timelines>
</DOMDocument>"##;

fn parsed_frames(scratch_name: &str) -> Vec<flex_xfl::Frame> {
    let dir = scratch(scratch_name);
    let path = write_zip(&dir, &[("DOMDocument.xml", DOC.as_bytes())]);
    let package = XflPackage::open(&path).unwrap();
    let document = package.parse_document().unwrap();
    document.timelines[0].layers[0].frames.clone()
}

#[test]
fn stored_morph_attrs_and_indices_parse() {
    let frames = parsed_frames("stored-morph-attrs");
    let frame = &frames[0];
    // The hints list inside MorphShape is not the frame's
    // morphHintsList (anicraft reads only the frame-level one).
    assert!(!frame.has_morph_hints);
    let morph = frame.stored_morph.as_ref().expect("stored morph parsed");
    assert_eq!(morph.acceleration, Some(25));
    assert_eq!(morph.mapping_type.as_deref(), Some("distributive"));
    assert_eq!(morph.segments.len(), 2);
    let seg = &morph.segments[0];
    assert_eq!(seg.fill_index_1, Some(-1));
    assert_eq!(seg.fill_index_2, Some(1));
    assert_eq!(seg.stroke_index_1, Some(-1));
    assert_eq!(seg.stroke_index_2, Some(2));
    assert_eq!(seg.curves.len(), 2);
    assert_eq!(seg.curves[0].is_line.as_deref(), Some("false"));
    assert_eq!(seg.curves[1].is_line.as_deref(), Some("true"));
    assert!(frames[1].stored_morph.is_none());
}

#[test]
fn stored_morph_points_parse() {
    let frames = parsed_frames("stored-morph-points");
    let morph = frames[0]
        .stored_morph
        .as_ref()
        .expect("stored morph parsed");
    let seg = &morph.segments[0];
    // Decimal points are in units of 256 twips; `#1.0` = 1<<8.
    assert_eq!(seg.start_point_a, Some((256.0, 0.0)));
    assert_eq!(seg.start_point_b, Some((512_000.0, 0.0)));
    let curve = &seg.curves[0];
    assert_eq!(curve.control_point_a, Some((512.0, 128.0)));
    assert_eq!(curve.anchor_point_a, Some((25_600.0, 51_200.0)));
    assert_eq!(curve.control_point_b, Some((76_800.0, 102_400.0)));
    assert_eq!(curve.anchor_point_b, Some((768.0, 0.0)));
    let seg2 = &morph.segments[1];
    assert_eq!(seg2.start_point_a, None, "malformed point stays None");
    assert_eq!(seg2.start_point_b, Some((256.0, 512.0)));
    assert!(seg2.curves.is_empty());
}
