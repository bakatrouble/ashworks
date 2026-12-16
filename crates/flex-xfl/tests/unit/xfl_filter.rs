//! Filter-element parse tests (`<filters>` children).

use super::xfl::{scratch, write_zip};
use flex_xfl::XflPackage;

const FILTER_DOC: &str = r##"<?xml version="1.0" encoding="utf-8"?>
<DOMDocument xmlns="http://ns.adobe.com/xfl/2008/">
 <timelines><DOMTimeline name="Main Timeline"><layers>
  <DOMLayer name="Art"><frames>
   <DOMFrame index="0"><elements>
    <DOMDynamicText name="txtBreath" width="45.8" height="15.9" isSelectable="false" lineType="multiline">
     <textRuns><DOMTextRun>
      <characters></characters>
      <textAttrs><DOMTextAttrs aliasText="false" bitmapSize="240" face="_sans" fillColor="#FFFFFF"/></textAttrs>
     </DOMTextRun></textRuns>
     <filters><DropShadowFilter blurX="3" blurY="3" distance="0" quality="3" strength="1.15"/></filters>
    </DOMDynamicText>
    <DOMSymbolInstance libraryItemName="breathSymbol" name="heldBreathSymbol">
     <filters><DropShadowFilter blurX="7" blurY="7" distance="0" knockout="true" quality="3" strength="0.47"/><GlowFilter blurX="5" color="#00FF00" alpha="0.5" inner="true"/><BlurFilter blurX="4" blurY="6" quality="2"/></filters>
    </DOMSymbolInstance>
   </elements></DOMFrame>
  </frames></DOMLayer>
 </layers></DOMTimeline></timelines>
</DOMDocument>"##;

fn assert_drop_shadow(entry: &flex_xfl::FilterEntry, blur: f64, strength: f64, knockout: bool) {
    let flex_xfl::FilterKind::DropShadow(data) = &entry.kind else {
        panic!("expected typed drop shadow");
    };
    assert_eq!((data.blur_x, data.blur_y), (Some(blur), Some(blur)));
    assert_eq!(data.distance, Some(0.0));
    assert_eq!(data.strength, Some(strength));
    assert_eq!(data.quality, Some(3.0));
    assert_eq!(data.knockout, knockout);
    assert_eq!(data.angle, None);
}

#[test]
fn filter_children_parse_typed() {
    let dir = scratch("filters");
    let path = write_zip(&dir, &[("DOMDocument.xml", FILTER_DOC.as_bytes())]);
    let pkg = XflPackage::open(&path).unwrap();
    let doc = pkg.parse_document().unwrap();
    let elements = &doc.timelines[0].layers[0].frames[0].elements;
    assert_eq!(elements.len(), 2);
    assert_eq!(elements[0].filters.len(), 1);
    assert_drop_shadow(&elements[0].filters[0], 3.0, 1.15, false);
    assert_eq!(
        elements[0].filters[0].raw_attrs.get("strength").unwrap(),
        "1.15"
    );
    assert_eq!(elements[1].filters.len(), 3);
    assert_drop_shadow(&elements[1].filters[0], 7.0, 0.47, true);
    let flex_xfl::FilterKind::Glow(glow) = &elements[1].filters[1].kind else {
        panic!("expected typed glow");
    };
    assert_eq!(glow.blur_x, Some(5.0));
    assert_eq!(glow.blur_y, None);
    assert_eq!(glow.color.as_deref(), Some("#00FF00"));
    assert_eq!(glow.alpha, Some(0.5));
    assert!(glow.inner);
    assert!(!glow.knockout);
    assert_eq!(elements[1].filters[1].raw_attrs.get("blurX").unwrap(), "5");
    let flex_xfl::FilterKind::Blur(blur) = &elements[1].filters[2].kind else {
        panic!("expected typed blur");
    };
    assert_eq!(
        (blur.blur_x, blur.blur_y, blur.quality),
        (Some(4.0), Some(6.0), Some(2.0))
    );
}
