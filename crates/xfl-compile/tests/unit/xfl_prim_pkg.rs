//! Synthetic-package primitive tests: DOMRectangleObject and
//! DOMOvalObject elements lower to filled DefineShapes via the
//! ordinary shape placement route.

fn synth_prim_package(
    tag: &str,
    symbol_xml: &str,
) -> (
    std::path::PathBuf,
    ash_xfl::XflPackage,
    ash_xfl::DomDocument,
    Vec<ash_xfl::SymbolItem>,
) {
    synth_prim_package_attrs(tag, "", symbol_xml)
}

fn synth_prim_package_attrs(
    tag: &str,
    symbol_attrs: &str,
    symbol_xml: &str,
) -> (
    std::path::PathBuf,
    ash_xfl::XflPackage,
    ash_xfl::DomDocument,
    Vec<ash_xfl::SymbolItem>,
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
 <DOMSymbolItem xmlns="http://ns.adobe.com/xfl/2008/2008" name="Prim" {symbol_attrs}>
  <timeline><DOMTimeline name="Prim"><layers>
   <DOMLayer name="Art"><frames><DOMFrame index="0" duration="1"><elements>
    {symbol_xml}
   </elements></DOMFrame></frames></DOMLayer>
  </layers></DOMTimeline></timeline>
 </DOMSymbolItem>"#
    );
    std::fs::write(dir.join("DOMDocument.xml"), doc_xml).unwrap();
    std::fs::write(dir.join("LIBRARY/Prim.xml"), sym_xml).unwrap();
    let package = ash_xfl::XflPackage::open(&dir).unwrap();
    let doc = package.parse_document().unwrap();
    let symbols = package.resolve_symbols(&doc).unwrap();
    (dir, package, doc, symbols)
}

fn first_shape(lowerer: &ash_xfl_compile::Lowerer<'_>) -> swf::Shape {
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
    let mut lowerer = ash_xfl_compile::Lowerer::new(&symbols);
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
    let mut lowerer = ash_xfl_compile::Lowerer::new(&symbols);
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
    let mut lowerer = ash_xfl_compile::Lowerer::new(&symbols);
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
    let mut lowerer = ash_xfl_compile::Lowerer::new(&symbols);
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

fn grid_tag(
    lowerer: &ash_xfl_compile::Lowerer<'_>,
) -> Option<(usize, u16, swf::Rectangle<swf::Twips>)> {
    lowerer
        .defs()
        .iter()
        .enumerate()
        .find_map(|(i, t)| match t {
            swf::Tag::DefineScalingGrid { id, splitter_rect } => Some((i, *id, *splitter_rect)),
            _ => None,
        })
}

const OVAL_EL: &str = r##"<DOMOvalObject x="0" y="0" objectWidth="100" objectHeight="100"><fill><SolidColor color="#00FF00"/></fill></DOMOvalObject>"##;

#[test]
fn symbol_scale_grid_emits_after_definition_with_twips_rect() {
    // Authored corners in pixels (left 10, right 90, top 10,
    // bottom 60) -> splitter rect in twips (x20), bound to
    // the symbol sprite id, immediately after its definition.
    let attrs =
        r#"scaleGridLeft="10" scaleGridRight="90" scaleGridTop="10.5" scaleGridBottom="60""#;
    let (dir, _package, _doc, symbols) = synth_prim_package_attrs("grid", attrs, OVAL_EL);
    let mut lowerer = ash_xfl_compile::Lowerer::new(&symbols);
    let sprite_id = lowerer
        .symbol_sprite(&symbols[0])
        .expect("gridded symbol lowers");
    let (grid_at, grid_id, rect) = grid_tag(&lowerer).expect("scaling grid emitted");
    assert_eq!(grid_id, sprite_id);
    let sprite_at = lowerer
        .defs()
        .iter()
        .position(|t| matches!(t, swf::Tag::DefineSprite(s) if s.id == sprite_id))
        .expect("sprite definition");
    assert_eq!(grid_at, sprite_at + 1, "grid follows its definition");
    assert_eq!(
        (
            rect.x_min.get(),
            rect.x_max.get(),
            rect.y_min.get(),
            rect.y_max.get()
        ),
        (200, 1800, 210, 1200)
    );
    let _ = std::fs::remove_dir_all(&dir);
    // No authored grid: no tag (byte-unchanged lowering).
    let (dir, _package, _doc, symbols) = synth_prim_package("grid-none", OVAL_EL);
    let mut lowerer = ash_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_some());
    assert!(grid_tag(&lowerer).is_none(), "no grid, no tag");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn negative_scale_grid_corners_emit_absolute_rect() {
    // Splitter rects are absolute symbol-space coordinates
    // (FFDec exports splitter/20 verbatim) and bounds may
    // start negative, so negative corners are admitted and
    // emitted as-is in twips (x20).
    let attrs =
        r#"scaleGridLeft="-60" scaleGridRight="61" scaleGridTop="-14" scaleGridBottom="14""#;
    let (dir, _package, _doc, symbols) =
        synth_prim_package_attrs("grid-negative-ok", attrs, OVAL_EL);
    let mut lowerer = ash_xfl_compile::Lowerer::new(&symbols);
    let sprite_id = lowerer
        .symbol_sprite(&symbols[0])
        .expect("negatively-gridded symbol lowers");
    let (_at, grid_id, rect) = grid_tag(&lowerer).expect("scaling grid emitted");
    assert_eq!(grid_id, sprite_id);
    assert_eq!(
        (
            rect.x_min.get(),
            rect.x_max.get(),
            rect.y_min.get(),
            rect.y_max.get()
        ),
        (-1200, 1220, -280, 280)
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn inverted_and_degenerate_scale_grids_pass_through_unchanged() {
    // SWFs carry splitter rects the player loads although the
    // corners are inverted or collapsed; the round trip keeps
    // them verbatim instead of gating the document.
    for (tag, attrs, expected) in [
        (
            "grid-inverted",
            r#"scaleGridLeft="90" scaleGridRight="10" scaleGridTop="10" scaleGridBottom="60""#,
            (1800, 200, 200, 1200),
        ),
        (
            "grid-degenerate",
            r#"scaleGridLeft="10" scaleGridRight="10" scaleGridTop="10" scaleGridBottom="60""#,
            (200, 200, 200, 1200),
        ),
        (
            "grid-thin-inverted",
            r#"scaleGridLeft="61.95" scaleGridRight="189" scaleGridTop="0.05" scaleGridBottom="-0.05""#,
            (1239, 3780, 1, -1),
        ),
    ] {
        let (dir, _package, _doc, symbols) = synth_prim_package_attrs(tag, attrs, OVAL_EL);
        let mut lowerer = ash_xfl_compile::Lowerer::new(&symbols);
        assert!(lowerer.symbol_sprite(&symbols[0]).is_some(), "{tag} lowers");
        let (_, _, rect) = grid_tag(&lowerer).expect("scaling grid emitted");
        assert_eq!(
            (
                rect.x_min.get(),
                rect.x_max.get(),
                rect.y_min.get(),
                rect.y_max.get()
            ),
            expected,
            "{tag}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn malformed_symbol_scale_grids_gate() {
    for (tag, attrs) in [
        ("grid-partial", r#"scaleGridLeft="10""#),
        (
            "grid-banana",
            r#"scaleGridLeft="10" scaleGridRight="90" scaleGridTop="10" scaleGridBottom="banana""#,
        ),
        // The single-attr spelling has no evidenced lowering
        // form: it gates instead of being silently ignored.
        ("grid-single", r#"scaleGrid="10 10 90 90""#),
    ] {
        let (dir, _package, _doc, symbols) = synth_prim_package_attrs(tag, attrs, OVAL_EL);
        let mut lowerer = ash_xfl_compile::Lowerer::new(&symbols);
        assert!(lowerer.symbol_sprite(&symbols[0]).is_none(), "{tag} gates");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn button_scale_grid_emits_after_button_definition() {
    use super::xfl::{frame_with, rect_interior, shape_element};
    use super::xfl_button::button_symbol;
    let mut prim = shape_element(rect_interior());
    prim.kind = ash_xfl::ElementKind::Primitive;
    let mut button = button_symbol("GridBtn", vec![frame_with(vec![prim], 0, None)]);
    button.scale_grid_corners = Some((10.0, 90.0, 10.0, 60.0));
    for (key, value) in [
        ("scaleGridLeft", "10"),
        ("scaleGridRight", "90"),
        ("scaleGridTop", "10"),
        ("scaleGridBottom", "60"),
    ] {
        button.raw_attrs.insert(key.to_string(), value.to_string());
    }
    let symbols = vec![button];
    let mut lowerer = ash_xfl_compile::Lowerer::new(&symbols);
    let id = lowerer.symbol_sprite(&symbols[0]).expect("button lowers");
    let defs = lowerer.defs();
    let button_at = defs
        .iter()
        .position(|t| matches!(t, swf::Tag::DefineButton2(b) if b.id == id))
        .expect("button definition");
    assert!(
        matches!(
            defs.get(button_at + 1),
            Some(swf::Tag::DefineScalingGrid { id: grid_id, .. }) if *grid_id == id
        ),
        "grid follows the button definition"
    );
}

#[test]
fn instance_and_stage_scale_grids_gate() {
    // Control: the unmutated synthetic document lowers.
    let (dir, _package, doc, symbols) = synth_prim_package("grid-inst-ok", OVAL_EL);
    let mut lowerer = ash_xfl_compile::Lowerer::new(&symbols);
    assert!(
        lowerer.document_tags(&doc).is_some(),
        "control document lowers"
    );
    let _ = std::fs::remove_dir_all(&dir);
    // Instance-level grid attrs (no evidenced form) gate.
    let (dir, _package, mut doc, symbols) = synth_prim_package("grid-inst", OVAL_EL);
    doc.timelines[0].layers[0].frames[0].elements[0]
        .raw_attrs
        .insert("scaleGridLeft".to_string(), "10".to_string());
    let mut lowerer = ash_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.document_tags(&doc).is_none(), "instance grid gates");
    let _ = std::fs::remove_dir_all(&dir);
    // Stage/document-level grid attrs have no character to
    // bind to: gate.
    let (dir, _package, mut doc, symbols) = synth_prim_package("grid-stage", OVAL_EL);
    doc.raw_attrs
        .insert("scaleGridTop".to_string(), "10".to_string());
    let mut lowerer = ash_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.document_tags(&doc).is_none(), "stage grid gates");
    let _ = std::fs::remove_dir_all(&dir);
}
