//! DOMRectangleObject/DOMOvalObject primitive parsing:
//! box/radii geometry synthesized into a shape interior
//! (twips), fills/strokes from `<fill>`/`<stroke>` children;
//! partial ovals and inner-radius ovals stay unshaped (gate).

use super::xfl::{scratch, write_zip};
use flex_xfl::{EdgeSegment, ElementKind, FillKind, XflPackage};

fn prim_element(name: &str, inner: &str) -> flex_xfl::TimelineElement {
    let doc = format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
 <DOMDocument xmlns="http://ns.adobe.com/xfl/2008/">
  <timelines><DOMTimeline name="Main Timeline"><layers>
   <DOMLayer name="Art"><frames>
    <DOMFrame index="0"><elements>{inner}</elements></DOMFrame>
   </frames></DOMLayer>
  </layers></DOMTimeline></timelines>
 </DOMDocument>"#
    );
    let dir = scratch(name);
    let path = write_zip(&dir, &[("DOMDocument.xml", doc.as_bytes())]);
    let pkg = XflPackage::open(&path).unwrap();
    let parsed = pkg.parse_document().unwrap();
    parsed.timelines[0].layers[0].frames[0].elements[0].clone()
}

#[test]
fn rectangle_prim_synthesizes_closed_outline_with_styles() {
    // Box (10,20) 100x50 px -> twips x20. Solid fill + stroke.
    let el = prim_element(
        "prim-rect",
        r##"<DOMRectangleObject x="10" y="20" objectWidth="100" objectHeight="50"><fill><SolidColor color="#112233" alpha="0.5"/></fill><stroke><SolidStroke weight="2"><fill><SolidColor color="#000000"/></fill></SolidStroke></stroke></DOMRectangleObject>"##,
    );
    assert_eq!(el.kind, ElementKind::Primitive);
    let shape = el.shape.as_ref().expect("primitive synthesizes interior");
    assert_eq!(shape.fills.len(), 1);
    assert!(matches!(
        &shape.fills[0].fill,
        FillKind::Solid { color, alpha }
            if color.as_deref() == Some("#112233") && *alpha == Some(0.5)
    ));
    assert_eq!(shape.strokes.len(), 1);
    assert_eq!(shape.strokes[0].weight, Some(2.0));
    assert_eq!(shape.edges.len(), 1);
    let edge = &shape.edges[0];
    assert!(edge.decodable);
    assert_eq!(
        (edge.fill_style_0, edge.fill_style_1, edge.stroke_style),
        (0, 1, 1)
    );
    // Closed outline in twips: (200,400)->(2200,400)->(2200,1400)->(200,1400)->close.
    assert_eq!(
        edge.segments,
        vec![
            EdgeSegment::MoveTo(200.0, 400.0),
            EdgeSegment::LineTo(2200.0, 400.0),
            EdgeSegment::LineTo(2200.0, 1400.0),
            EdgeSegment::LineTo(200.0, 1400.0),
            EdgeSegment::LineTo(200.0, 400.0),
        ]
    );
}

#[test]
fn rectangle_prim_corner_radii_become_quads() {
    let el = prim_element(
        "prim-rect-radii",
        r##"<DOMRectangleObject x="0" y="0" objectWidth="100" objectHeight="80" topLeftRadius="10" topRightRadius="0" bottomLeftRadius="0" bottomRightRadius="20"><fill><SolidColor color="#FF0000"/></fill></DOMRectangleObject>"##,
    );
    let shape = el.shape.as_ref().expect("interior");
    let edge = &shape.edges[0];
    assert!(edge.decodable);
    let curves: Vec<&EdgeSegment> = edge
        .segments
        .iter()
        .filter(|s| matches!(s, EdgeSegment::CurveTo(..)))
        .collect();
    assert_eq!(curves.len(), 2, "only the two rounded corners curve");
    // Top-left corner (clockwise order, last): control (0,0) to (200,0).
    assert_eq!(
        edge.segments.last(),
        Some(&EdgeSegment::CurveTo(0.0, 0.0, 200.0, 0.0))
    );
    // Bottom-right corner: control at box corner (2000,1600)
    // to (1600,1600) [20px=400tw radius].
    assert!(
        curves
            .iter()
            .any(|s| matches!(s, EdgeSegment::CurveTo(2000.0, 1600.0, 1600.0, 1600.0)))
    );
}

#[test]
fn oval_prim_full_synthesizes_closed_curve_outline() {
    // Box (0,0) 100x100 px: center (1000,1000) twips, r=1000.
    let el = prim_element(
        "prim-oval",
        r##"<DOMOvalObject x="0" y="0" objectWidth="100" objectHeight="100" endAngle="0"><fill><SolidColor color="#00FF00"/></fill></DOMOvalObject>"##,
    );
    let shape = el.shape.as_ref().expect("interior");
    let edge = &shape.edges[0];
    assert!(edge.decodable);
    assert_eq!(
        edge.segments.first(),
        Some(&EdgeSegment::MoveTo(2000.0, 1000.0))
    );
    let curves: Vec<&EdgeSegment> = edge
        .segments
        .iter()
        .filter(|s| matches!(s, EdgeSegment::CurveTo(..)))
        .collect();
    assert!(curves.len() >= 4, "ellipse approximated by quadratics");
    // Chain closes at the start point; quadrant extremes exact.
    let ends: Vec<(f64, f64)> = curves
        .iter()
        .filter_map(|s| match s {
            EdgeSegment::CurveTo(_, _, x, y) => Some((*x, *y)),
            _ => None,
        })
        .collect();
    assert_eq!(ends.last(), Some(&(2000.0, 1000.0)));
    for extreme in [(1000.0, 2000.0), (0.0, 1000.0), (1000.0, 0.0)] {
        assert!(ends.contains(&extreme), "missing extreme {extreme:?}");
    }
}

#[test]
fn partial_and_donut_ovals_stay_unshaped() {
    // Partial arc (start != end): gates (shape stays None).
    let el = prim_element(
        "prim-oval-partial",
        r#"<DOMOvalObject x="0" y="0" objectWidth="100" objectHeight="100" startAngle="0" endAngle="180" closePath="true"><fill><SolidColor/></fill></DOMOvalObject>"#,
    );
    assert!(el.shape.is_none(), "partial oval gates");
    // Inner radius (donut): gates.
    let el = prim_element(
        "prim-oval-donut",
        r#"<DOMOvalObject x="0" y="0" objectWidth="100" objectHeight="100" innerRadius="40"><fill><SolidColor/></fill></DOMOvalObject>"#,
    );
    assert!(el.shape.is_none(), "donut oval gates");
    // Non-positive box: gates.
    let el = prim_element(
        "prim-rect-bad",
        r#"<DOMRectangleObject x="0" y="0" objectWidth="0" objectHeight="10"><fill><SolidColor/></fill></DOMRectangleObject>"#,
    );
    assert!(el.shape.is_none(), "degenerate box gates");
}
