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

#[test]
fn slash_token_decodes_as_line() {
    // BreastExpPlus Chest outline uses `/x y` line segments
    // (paired record is a straight edge with a stroke switch).
    let dir = scratch("slash-line");
    let doc = r#"<?xml version="1.0" encoding="utf-8"?>
<DOMDocument xmlns="http://ns.adobe.com/xfl/2008/">
 <timelines><DOMTimeline name="Main Timeline"><layers>
  <DOMLayer name="Art"><frames>
   <DOMFrame index="0"><elements>
    <DOMShape>
     <edges><Edge strokeStyle="2" edges="!5462 3458/5561 4010!5561 4010/5566 4375"/></edges>
    </DOMShape>
   </elements></DOMFrame>
  </frames></DOMLayer>
 </layers></DOMTimeline></timelines>
</DOMDocument>"#;
    let path = write_zip(&dir, &[("DOMDocument.xml", doc.as_bytes())]);
    let pkg = XflPackage::open(&path).unwrap();
    let doc = pkg.parse_document().unwrap();
    let elements = &doc.timelines[0].layers[0].frames[0].elements;
    let shape = elements[0].shape.as_ref().expect("shape");
    assert!(shape.edges[0].decodable);
    assert_eq!(
        shape.edges[0].segments,
        vec![
            flex_xfl::EdgeSegment::MoveTo(5462.0, 3458.0),
            flex_xfl::EdgeSegment::LineTo(5561.0, 4010.0),
            flex_xfl::EdgeSegment::LineTo(5566.0, 4375.0),
        ]
    );
}

const GRADIENT_DOC: &str = r##"<?xml version="1.0" encoding="utf-8"?>
<DOMDocument xmlns="http://ns.adobe.com/xfl/2008/">
 <timelines><DOMTimeline name="Main Timeline"><layers>
  <DOMLayer name="Art"><frames>
   <DOMFrame index="0"><elements>
    <DOMShape>
     <fills>
      <FillStyle index="1"><LinearGradient spreadMethod="reflect" interpolationMethod="linearRGB"><matrix><Matrix a="0" b="0.00787353515625" c="-0.00787353515625" d="0" tx="143.5" ty="7.55"/></matrix><GradientEntry color="#5B5D5E" ratio="0"/><GradientEntry color="#B7BABC" alpha="0.298039215686275" ratio="0.992156862745098"/></LinearGradient></FillStyle>
      <FillStyle index="2"><RadialGradient focalPointRatio="-0.447058823529412"><matrix><Matrix a="-0.301010131835938" b="0.617156982421875" c="-0.154281616210938" d="-0.0752410888671875" tx="11.75" ty="71.6"/></matrix><GradientEntry color="#FFFFFF" ratio="0.137254901960784"/><GradientEntry color="#FFFFFF" alpha="0" ratio="0.274509803921569"/></RadialGradient></FillStyle>
     </fills>
     <edges><Edge fillStyle1="1" edges="!0 0|10 0"/></edges>
    </DOMShape>
   </elements></DOMFrame>
  </frames></DOMLayer>
 </layers></DOMTimeline></timelines>
</DOMDocument>"##;

#[test]
fn gradient_fills_decode_matrix_entries_and_focal() {
    let dir = scratch("gradient-decode");
    let path = write_zip(&dir, &[("DOMDocument.xml", GRADIENT_DOC.as_bytes())]);
    let pkg = XflPackage::open(&path).unwrap();
    let doc = pkg.parse_document().unwrap();
    let elements = &doc.timelines[0].layers[0].frames[0].elements;
    let shape = elements[0].shape.as_ref().expect("shape");
    assert_eq!(shape.fills.len(), 2);
    let flex_xfl::FillKind::LinearGradient {
        spread_method,
        interpolation_method,
        matrix,
        entries,
    } = &shape.fills[0].fill
    else {
        panic!("expected linear gradient");
    };
    assert_eq!(spread_method.as_deref(), Some("reflect"));
    assert_eq!(interpolation_method.as_deref(), Some("linearRGB"));
    let m = matrix.expect("matrix");
    assert_eq!((m.b, m.tx, m.ty), (0.007_873_535_156_25, 143.5, 7.55));
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[1].color.as_deref(), Some("#B7BABC"));
    assert_eq!(entries[1].alpha, Some(0.298_039_215_686_275));
    let flex_xfl::FillKind::RadialGradient {
        focal_point_ratio,
        entries,
        ..
    } = &shape.fills[1].fill
    else {
        panic!("expected radial gradient");
    };
    assert_eq!(*focal_point_ratio, Some(-0.447_058_823_529_412));
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].ratio, Some(0.137_254_901_960_784));
    assert_eq!(entries[1].alpha, Some(0.0));
}
