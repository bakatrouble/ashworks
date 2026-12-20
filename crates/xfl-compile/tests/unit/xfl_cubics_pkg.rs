//! Synthetic-package cubics-only shape test: a symbol whose
//! shape outline is authored purely with a cubic Bezier
//! (`cubics` attr, no `edges`) lowers to a filled DefineShape
//! whose records are quadratics approximating the cubic.

#[test]
fn cubics_only_shape_lowers_to_curved_define_shape() {
    let dir = std::env::temp_dir()
        .join(format!("flex-media-cubics-pkg-{}", std::process::id()))
        .join("CubicsPkg.xfl");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("LIBRARY")).unwrap();
    let doc_xml = r#"<?xml version="1.0" encoding="utf-8"?>
 <DOMDocument xmlns="http://ns.adobe.com/xfl/2008/2008">
  <symbols><Include href="LIBRARY/Bump.xml"/></symbols>
  <timelines><DOMTimeline name="Main Timeline"><layers>
   <DOMLayer name="Main"><frames><DOMFrame index="0" duration="1"><elements>
    <DOMSymbolInstance libraryItemName="Bump" name="bump"/>
   </elements></DOMFrame></frames></DOMLayer>
  </layers></DOMTimeline></timelines>
 </DOMDocument>"#;
    let bump_xml = r##"<?xml version="1.0" encoding="utf-8"?>
 <DOMSymbolItem xmlns="http://ns.adobe.com/xfl/2008/2008" name="Bump">
  <timeline><DOMTimeline name="Bump"><layers>
   <DOMLayer name="Art"><frames><DOMFrame index="0" duration="1"><elements>
    <DOMShape>
     <fills><FillStyle index="1"><SolidColor color="#FF0000"/></FillStyle></fills>
     <edges><Edge fillStyle1="1" cubics="!0 0(;0,200 200,200 200,0);!200 0|0 0"/></edges>
    </DOMShape>
   </elements></DOMFrame></frames></DOMLayer>
  </layers></DOMTimeline></timeline>
 </DOMSymbolItem>"##;
    std::fs::write(dir.join("DOMDocument.xml"), doc_xml).unwrap();
    std::fs::write(dir.join("LIBRARY/Bump.xml"), bump_xml).unwrap();
    let package = flex_xfl::XflPackage::open(&dir).unwrap();
    let doc = package.parse_document().unwrap();
    let symbols = package.resolve_symbols(&doc).unwrap();
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    let sprite_id = lowerer
        .symbol_sprite(&symbols[0])
        .expect("cubics-only shape lowers");
    assert!(sprite_id > 0);
    let shape = lowerer
        .defs()
        .iter()
        .find_map(|t| match t {
            swf::Tag::DefineShape(s) => Some(s.as_ref().clone()),
            _ => None,
        })
        .expect("DefineShape emitted");
    let curved = shape
        .shape
        .iter()
        .filter(|r| matches!(r, swf::ShapeRecord::CurvedEdge { .. }))
        .count();
    assert!(curved >= 1, "cubic approximated by curved records");
    // Bounds cover the cubic's extent (twips as authored).
    assert!(shape.shape_bounds.x_min.get() <= 0);
    assert!(shape.shape_bounds.x_max.get() >= 200);
    assert!(shape.shape_bounds.y_min.get() <= 0);
    // Cubic peaks at y=150 (t=0.5); bounds cover the curve.
    assert!(shape.shape_bounds.y_max.get() >= 150);
    let _ = std::fs::remove_dir_all(&dir);
}
