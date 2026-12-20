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
     <filters><DropShadowFilter blurX="7" blurY="7" distance="0" knockout="true" quality="3" strength="0.47"/><GlowFilter blurX="5" color="#00FF00" alpha="0.5" inner="true"/><BlurFilter blurX="4" blurY="6" quality="2"/><BevelFilter blurX="3" blurY="4" angle="90" distance="2.5" strength="1.15" quality="2" knockout="true" type="full" highlightColor="#00FF00" highlightAlpha="0.5" shadowColor="#FF0000"/><GradientBevelFilter blurX="6" angle="30" distance="3" strength="0.8" quality="3" type="outer"><GradientEntry color="#FF0000" alpha="0.5" ratio="0.25"/><GradientEntry color="#0000FF" ratio="1"/></GradientBevelFilter><GradientGlowFilter blurX="7" blurY="8" knockout="true"><GradientEntry color="#00FF00"/></GradientGlowFilter><AdjustColorFilter brightness="50" contrast="-20" saturation="30" hue="90"/><ConvolutionFilter matrixX="3" matrixY="3" matrix="0 -1 0 -1 5 -1 0 -1 0" divideBy="1" bias="0" preserveAlpha="true" clamp="true"/><DisplacementMapFilter scale="20" componentX="R" componentY="G" mode="wrap"/></filters>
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

fn assert_glow(entry: &flex_xfl::FilterEntry) {
    let flex_xfl::FilterKind::Glow(glow) = &entry.kind else {
        panic!("expected typed glow");
    };
    assert_eq!(glow.blur_x, Some(5.0));
    assert_eq!(glow.blur_y, None);
    assert_eq!(glow.color.as_deref(), Some("#00FF00"));
    assert_eq!(glow.alpha, Some(0.5));
    assert!(glow.inner);
    assert!(!glow.knockout);
    assert_eq!(entry.raw_attrs.get("blurX").unwrap(), "5");
}

fn assert_blur(entry: &flex_xfl::FilterEntry) {
    let flex_xfl::FilterKind::Blur(blur) = &entry.kind else {
        panic!("expected typed blur");
    };
    assert_eq!(
        (blur.blur_x, blur.blur_y, blur.quality),
        (Some(4.0), Some(6.0), Some(2.0))
    );
}

fn assert_bevel(entry: &flex_xfl::FilterEntry) {
    let flex_xfl::FilterKind::Bevel(bevel) = &entry.kind else {
        panic!("expected typed bevel");
    };
    assert_eq!((bevel.blur_x, bevel.blur_y), (Some(3.0), Some(4.0)));
    assert_eq!((bevel.angle, bevel.distance), (Some(90.0), Some(2.5)));
    assert_eq!((bevel.strength, bevel.quality), (Some(1.15), Some(2.0)));
    assert!(bevel.knockout);
    assert_eq!(bevel.bevel_type.as_deref(), Some("full"));
    assert_eq!(bevel.highlight_color.as_deref(), Some("#00FF00"));
    assert_eq!(bevel.highlight_alpha, Some(0.5));
    assert_eq!(bevel.shadow_color.as_deref(), Some("#FF0000"));
    assert_eq!(bevel.shadow_alpha, None);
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
    assert_eq!(elements[1].filters.len(), 9);
    assert_drop_shadow(&elements[1].filters[0], 7.0, 0.47, true);
    assert_glow(&elements[1].filters[1]);
    assert_blur(&elements[1].filters[2]);
    assert_bevel(&elements[1].filters[3]);
    assert_gradient_bevel(&elements[1].filters[4]);
    assert_gradient_glow(&elements[1].filters[5]);
    let flex_xfl::FilterKind::AdjustColor(adjust) = &elements[1].filters[6].kind else {
        panic!("expected typed adjust color");
    };
    assert_eq!(
        (
            adjust.brightness,
            adjust.contrast,
            adjust.saturation,
            adjust.hue
        ),
        (Some(50.0), Some(-20.0), Some(30.0), Some(90.0))
    );
    // Convolution/DisplacementMap have no authored XFL
    // encoding in FFDec, the JPEXS schema, or Phoenix (no
    // element definitions exist): preserved raw as Unknown.
    let conv = &elements[1].filters[7];
    assert_eq!(
        conv.kind,
        flex_xfl::FilterKind::Unknown("ConvolutionFilter".to_string())
    );
    assert_eq!(
        conv.raw_attrs.get("matrix").unwrap(),
        "0 -1 0 -1 5 -1 0 -1 0"
    );
    assert_eq!(conv.raw_attrs.get("matrixX").unwrap(), "3");
    let disp = &elements[1].filters[8];
    assert_eq!(
        disp.kind,
        flex_xfl::FilterKind::Unknown("DisplacementMapFilter".to_string())
    );
    assert_eq!(disp.raw_attrs.get("componentX").unwrap(), "R");
    assert_eq!(disp.raw_attrs.get("mode").unwrap(), "wrap");
}

fn assert_gradient_bevel(entry: &flex_xfl::FilterEntry) {
    let flex_xfl::FilterKind::GradientBevel(data) = &entry.kind else {
        panic!("expected typed gradient bevel");
    };
    assert_eq!(data.blur_x, Some(6.0));
    assert_eq!(data.angle, Some(30.0));
    assert_eq!(
        (data.distance, data.strength, data.quality),
        (Some(3.0), Some(0.8), Some(3.0))
    );
    assert_eq!(data.bevel_type.as_deref(), Some("outer"));
    assert_eq!(data.entries.len(), 2);
    let first = &data.entries[0];
    assert_eq!(first.color.as_deref(), Some("#FF0000"));
    assert_eq!((first.alpha, first.ratio), (Some(0.5), Some(0.25)));
    let second = &data.entries[1];
    assert_eq!(second.color.as_deref(), Some("#0000FF"));
    assert_eq!((second.alpha, second.ratio), (None, Some(1.0)));
}

fn assert_gradient_glow(entry: &flex_xfl::FilterEntry) {
    let flex_xfl::FilterKind::GradientGlow(data) = &entry.kind else {
        panic!("expected typed gradient glow");
    };
    assert_eq!((data.blur_x, data.blur_y), (Some(7.0), Some(8.0)));
    assert!(data.knockout);
    assert_eq!(data.entries.len(), 1);
    assert_eq!(data.entries[0].color.as_deref(), Some("#00FF00"));
    assert_eq!(data.entries[0].ratio, None);
}
