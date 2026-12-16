//! Synthetic-package primitive tests: DOMRectangleObject and
//! DOMOvalObject elements lower to filled DefineShapes via the
//! ordinary shape placement route.

fn synth_prim_package(
    tag: &str,
    symbol_xml: &str,
) -> (
    std::path::PathBuf,
    flex_xfl::XflPackage,
    flex_xfl::DomDocument,
    Vec<flex_xfl::SymbolItem>,
) {
    let dir = std::env::temp_dir()
        .join(format!("flex-media-prim-pkg-{}-{tag}", std::process::id()))
        .join("PrimPkg.xfl");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("LIBRARY")).unwrap();
    let doc_xml = r#"<?xml version="1.0" encoding="utf-8"?>
 <DOMDocument xmlns="http://ns.adobe.com/xfl/2008/2008">
  <symbols><Include href="LIBRARY/Prim.xml"/></symbols>
  <timelines><DOMTimeline name="Main Timeline"><layers>
   <DOMLayer name="Main"><frames><DOMFrame index="0" duration="1"><elements>
    <DOMSymbolInstance libraryItemName="Prim" name="prim"/>
   </elements></DOMFrame></frames></DOMLayer>
  </layers></DOMTimeline></timelines>
 </DOMDocument>"#;
    let sym_xml = format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
 <DOMSymbolItem xmlns="http://ns.adobe.com/xfl/2008/2008" name="Prim">
  <timeline><DOMTimeline name="Prim"><layers>
   <DOMLayer name="Art"><frames><DOMFrame index="0" duration="1"><elements>
    {symbol_xml}
   </elements></DOMFrame></frames></DOMLayer>
  </layers></DOMTimeline></timeline>
 </DOMSymbolItem>"#
    );
    std::fs::write(dir.join("DOMDocument.xml"), doc_xml).unwrap();
    std::fs::write(dir.join("LIBRARY/Prim.xml"), sym_xml).unwrap();
    let package = flex_xfl::XflPackage::open(&dir).unwrap();
    let doc = package.parse_document().unwrap();
    let symbols = package.resolve_symbols(&doc).unwrap();
    (dir, package, doc, symbols)
}

fn first_shape(lowerer: &flex_media::Lowerer<'_>) -> swf::Shape {
    lowerer
        .defs()
        .iter()
        .find_map(|t| match t {
            swf::Tag::DefineShape(s) => Some(s.as_ref().clone()),
            _ => None,
        })
        .expect("DefineShape emitted")
}

#[test]
fn rectangle_primitive_lowers_to_filled_shape() {
    let prim = r##"<DOMRectangleObject x="10" y="20" objectWidth="100" objectHeight="50" topLeftRadius="10"><fill><SolidColor color="#112233"/></fill><stroke><SolidStroke weight="2"><fill><SolidColor color="#000000"/></fill></SolidStroke></stroke></DOMRectangleObject>"##;
    let (dir, _package, _doc, symbols) = synth_prim_package("rect", prim);
    let mut lowerer = flex_media::Lowerer::new(&symbols);
    assert!(
        lowerer.symbol_sprite(&symbols[0]).is_some(),
        "rectangle primitive lowers"
    );
    let shape = first_shape(&lowerer);
    assert_eq!(shape.styles.fill_styles.len(), 1);
    assert_eq!(shape.styles.line_styles.len(), 1);
    // Rounded top-left corner curves; plain corners are lines.
    assert!(
        shape
            .shape
            .iter()
            .any(|r| matches!(r, swf::ShapeRecord::CurvedEdge { .. })),
        "corner radius curves"
    );
    // Box in twips: x 200..2200, y 400..1400 (plus stroke growth).
    assert!(shape.shape_bounds.x_min.get() <= 200);
    assert!(shape.shape_bounds.x_max.get() >= 2200);
    assert!(shape.shape_bounds.y_min.get() <= 400);
    assert!(shape.shape_bounds.y_max.get() >= 1400);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn oval_partial_and_donut_primitives_lower() {
    // Partial pie (0 -> 180 clockwise through south): the
    // lower half-disc including the center point.
    let prim = r##"<DOMOvalObject x="0" y="0" objectWidth="100" objectHeight="100" startAngle="0" endAngle="180"><fill><SolidColor color="#00FF00"/></fill></DOMOvalObject>"##;
    let (dir, _package, _doc, symbols) = synth_prim_package("oval-partial", prim);
    let mut lowerer = flex_media::Lowerer::new(&symbols);
    assert!(
        lowerer.symbol_sprite(&symbols[0]).is_some(),
        "partial oval lowers"
    );
    let shape = first_shape(&lowerer);
    assert_eq!(shape.styles.fill_styles.len(), 1);
    assert_eq!(shape.edge_bounds.x_min.get(), 0);
    assert_eq!(shape.edge_bounds.x_max.get(), 2000);
    assert_eq!(shape.edge_bounds.y_min.get(), 1000, "pie closes at center");
    assert_eq!(shape.edge_bounds.y_max.get(), 2000);
    let _ = std::fs::remove_dir_all(&dir);
    // Full donut (innerRadius 50%): outer loop plus the
    // reversed inner loop doubles the curved records.
    let prim = r##"<DOMOvalObject x="0" y="0" objectWidth="100" objectHeight="100" innerRadius="50"><fill><SolidColor color="#00FF00"/></fill></DOMOvalObject>"##;
    let (dir, _package, _doc, symbols) = synth_prim_package("oval-donut", prim);
    let mut lowerer = flex_media::Lowerer::new(&symbols);
    assert!(
        lowerer.symbol_sprite(&symbols[0]).is_some(),
        "donut oval lowers"
    );
    let shape = first_shape(&lowerer);
    assert_eq!(shape.styles.fill_styles.len(), 1);
    let curved = shape
        .shape
        .iter()
        .filter(|r| matches!(r, swf::ShapeRecord::CurvedEdge { .. }))
        .count();
    assert!(curved >= 8, "outer + inner ellipse curves: {curved}");
    assert_eq!(shape.edge_bounds.x_max.get(), 2000);
    assert_eq!(shape.edge_bounds.y_max.get(), 2000);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn oval_primitive_lowers_to_curved_filled_shape() {
    let prim = r##"<DOMOvalObject x="0" y="0" objectWidth="100" objectHeight="60"><fill><SolidColor color="#00FF00"/></fill></DOMOvalObject>"##;
    let (dir, _package, _doc, symbols) = synth_prim_package("oval", prim);
    let mut lowerer = flex_media::Lowerer::new(&symbols);
    assert!(
        lowerer.symbol_sprite(&symbols[0]).is_some(),
        "oval primitive lowers"
    );
    let shape = first_shape(&lowerer);
    assert_eq!(shape.styles.fill_styles.len(), 1);
    let curved = shape
        .shape
        .iter()
        .filter(|r| matches!(r, swf::ShapeRecord::CurvedEdge { .. }))
        .count();
    assert!(curved >= 4, "ellipse approximated by curved records");
    // Box 2000x1200 twips; curve extremes reach the box edges.
    assert_eq!(shape.edge_bounds.x_max.get(), 2000);
    assert_eq!(shape.edge_bounds.y_max.get(), 1200);
    assert_eq!(shape.edge_bounds.x_min.get(), 0);
    assert_eq!(shape.edge_bounds.y_min.get(), 0);
    let _ = std::fs::remove_dir_all(&dir);
}
