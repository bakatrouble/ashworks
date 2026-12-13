//! Morph-token / alternate-edge parse tests (slice I).

use super::xfl::{scratch, write_zip};
use flex_xfl::XflPackage;

const MORPH_DOC: &str = r##"<?xml version="1.0" encoding="utf-8"?>
<DOMDocument xmlns="http://ns.adobe.com/xfl/2008/">
 <timelines><DOMTimeline name="Main Timeline"><layers>
  <DOMLayer name="Art"><frames>
   <DOMFrame index="0"><elements>
    <DOMShape>
     <fills><FillStyle index="1"><SolidColor color="#FFFFFF"/></FillStyle></fills>
     <edges>
      <Edge fillStyle1="1" edges="!12 -24[5 -9 -3 -5!-42 -5[#FFFFC7.61 #2.3B -66 5"/>
      <Edge cubics="!-88 101(;-66,101 -65,116 -65,120q-88 101Q-65 101q-65 120);"/>
     </edges>
    </DOMShape>
    <DOMShape>
     <edges>
      <Edge cubics="!0 0(;1,2 3,4 5,6q0 0Q1 2q3 4);"/>
     </edges>
    </DOMShape>
   </elements></DOMFrame>
  </frames></DOMLayer>
 </layers></DOMTimeline></timelines>
</DOMDocument>"##;

#[test]
fn morph_quad_decodes_and_cubics_mark_alternate() {
    let dir = scratch("morph-alternate");
    let path = write_zip(&dir, &[("DOMDocument.xml", MORPH_DOC.as_bytes())]);
    let pkg = XflPackage::open(&path).unwrap();
    let doc = pkg.parse_document().unwrap();
    let elements = &doc.timelines[0].layers[0].frames[0].elements;
    let shape = elements[0].shape.as_ref().expect("shape");
    let morph_edge = &shape.edges[0];
    assert!(morph_edge.decodable, "morph quad must decode");
    assert!(!morph_edge.alternate);
    // `#FFFFC7.61` = -57 + 97/256; `#2.3B` = 2 + 59/256.
    assert_eq!(
        morph_edge.segments.last(),
        Some(&flex_xfl::EdgeSegment::CurveTo(
            -57.0 + 97.0 / 256.0,
            2.0 + 59.0 / 256.0,
            -66.0,
            5.0
        ))
    );
    let cubics_edge = &shape.edges[1];
    assert!(
        cubics_edge.alternate,
        "cubics beside an edges edge is alternate"
    );
    assert!(!cubics_edge.decodable);
    assert!(cubics_edge.cubics_raw.is_some());
    // Cubics-only shape: no edges sibling, stays gated.
    let solo = elements[1].shape.as_ref().expect("shape");
    assert!(!solo.edges[0].alternate);
    assert!(!solo.edges[0].decodable);
}
