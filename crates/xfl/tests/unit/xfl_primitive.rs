//! DOMRectangleObject/DOMOvalObject primitive parsing:
//! box/radii geometry synthesized into a shape interior
//! (twips), fills/strokes from `<fill>`/`<stroke>` children;
//! partial ovals and inner-radius ovals stay unshaped (gate).

use super::xfl::{scratch, write_zip};
use ash_xfl::{EdgeSegment, ElementKind, FillKind, XflPackage};
use std::f64::consts::FRAC_1_SQRT_2;

fn prim_element(name: &str, inner: &str) -> ash_xfl::TimelineElement {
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

fn curve_ends(edge: &ash_xfl::ShapeEdge) -> Vec<(f64, f64)> {
    edge.segments
        .iter()
        .filter_map(|s| match s {
            EdgeSegment::CurveTo(_, _, x, y) => Some((*x, *y)),
            _ => None,
        })
        .collect()
}

#[test]
fn oval_partial_arc_closes_through_center() {
    // Box (0,0) 100x100 px: center (1000,1000), r=1000 twips.
    // 0 -> 180 clockwise from three o'clock passes south.
    let el = prim_element(
        "prim-oval-partial",
        r#"<DOMOvalObject x="0" y="0" objectWidth="100" objectHeight="100" startAngle="0" endAngle="180" closePath="true"><fill><SolidColor/></fill></DOMOvalObject>"#,
    );
    let shape = el.shape.as_ref().expect("partial pie synthesizes");
    let edge = &shape.edges[0];
    assert_eq!(
        edge.segments.first(),
        Some(&EdgeSegment::MoveTo(2000.0, 1000.0))
    );
    let ends = curve_ends(edge);
    assert!(ends.contains(&(1000.0, 2000.0)), "south extreme on arc");
    assert!(ends.contains(&(0.0, 1000.0)), "arc ends at west point");
    // Close path through the center back to the start point.
    assert_eq!(
        edge.segments[edge.segments.len() - 2],
        EdgeSegment::LineTo(1000.0, 1000.0)
    );
    assert_eq!(
        edge.segments.last(),
        Some(&EdgeSegment::LineTo(2000.0, 1000.0))
    );
    assert_eq!(edge.fill_style_1, 1);
}

#[test]
fn oval_donut_full_has_reversed_inner_contour() {
    // innerRadius is a percentage of the oval size (50 -> the
    // inner ellipse radii halve): center (1000,1000), inner
    // r=500. The inner contour runs counter-clockwise (north
    // first) so the nonzero fill leaves a hole.
    let el = prim_element(
        "prim-oval-donut",
        r#"<DOMOvalObject x="0" y="0" objectWidth="100" objectHeight="100" innerRadius="50"><fill><SolidColor/></fill></DOMOvalObject>"#,
    );
    let shape = el.shape.as_ref().expect("donut synthesizes");
    let edge = &shape.edges[0];
    let inner_start = edge
        .segments
        .iter()
        .position(|s| *s == EdgeSegment::MoveTo(1500.0, 1000.0))
        .expect("inner contour starts at its east point");
    let ends = curve_ends(edge);
    for extreme in [
        (2000.0, 1000.0),
        (1000.0, 2000.0),
        (0.0, 1000.0),
        (1000.0, 0.0),
        (1500.0, 1000.0),
        (1000.0, 1500.0),
        (500.0, 1000.0),
        (1000.0, 500.0),
    ] {
        assert!(ends.contains(&extreme), "missing extreme {extreme:?}");
    }
    // First inner-contour curve heads north (y decreases):
    let first_inner_end = edge.segments[inner_start + 1..]
        .iter()
        .find_map(|s| match s {
            EdgeSegment::CurveTo(_, _, x, y) => Some((*x, *y)),
            _ => None,
        })
        .expect("inner curves");
    assert!(
        first_inner_end.1 < 1000.0,
        "inner contour is counter-clockwise: {first_inner_end:?}"
    );
}

#[test]
fn oval_donut_partial_ring_segment_closes() {
    // 0 -> 90 ring segment, inner 50%: outer arc east->south,
    // line in to the inner south point, inner arc back to
    // inner east, line out to the outer start.
    let el = prim_element(
        "prim-oval-ring",
        r#"<DOMOvalObject x="0" y="0" objectWidth="100" objectHeight="100" startAngle="0" endAngle="90" innerRadius="50" closePath="true"><fill><SolidColor/></fill></DOMOvalObject>"#,
    );
    let shape = el.shape.as_ref().expect("ring segment synthesizes");
    let edge = &shape.edges[0];
    let lines: Vec<&EdgeSegment> = edge
        .segments
        .iter()
        .filter(|s| matches!(s, EdgeSegment::LineTo(..)))
        .collect();
    assert_eq!(
        lines,
        vec![
            &EdgeSegment::LineTo(1000.0, 1500.0),
            &EdgeSegment::LineTo(2000.0, 1000.0),
        ]
    );
    let ends = curve_ends(edge);
    assert!(ends.contains(&(1000.0, 2000.0)), "outer south extreme");
    assert!(ends.contains(&(1500.0, 1000.0)), "inner arc returns east");
}

#[test]
fn oval_open_partial_path_suppresses_fill() {
    // closePath=false: only the stroke is drawn (Adobe
    // manual), encoded as an open arc with no fill side.
    let el = prim_element(
        "prim-oval-open",
        r##"<DOMOvalObject x="0" y="0" objectWidth="100" objectHeight="100" startAngle="0" endAngle="180" closePath="false"><fill><SolidColor/></fill><stroke><SolidStroke weight="2"><fill><SolidColor color="#000000"/></fill></SolidStroke></stroke></DOMOvalObject>"##,
    );
    let shape = el.shape.as_ref().expect("open arc synthesizes");
    let edge = &shape.edges[0];
    assert_eq!(edge.fill_style_1, 0, "open path carries no fill");
    assert_eq!(edge.stroke_style, 1);
    assert!(
        !edge.segments.contains(&EdgeSegment::LineTo(1000.0, 1000.0)),
        "no center close lines"
    );
    assert_eq!(
        curve_ends(edge).last(),
        Some(&(0.0, 1000.0)),
        "arc ends at the west point, open"
    );
}

#[test]
fn oval_out_of_range_and_degenerate_stay_unshaped() {
    for (name, inner) in [
        // innerRadius is a percentage 0..=99 (JSFL range).
        (
            "prim-oval-inner100",
            r#"<DOMOvalObject x="0" y="0" objectWidth="100" objectHeight="100" innerRadius="100"><fill><SolidColor/></fill></DOMOvalObject>"#,
        ),
        (
            "prim-oval-innerneg",
            r#"<DOMOvalObject x="0" y="0" objectWidth="100" objectHeight="100" innerRadius="-1"><fill><SolidColor/></fill></DOMOvalObject>"#,
        ),
        // Angles are 0..=360 (JSFL acceptable values).
        (
            "prim-oval-angneg",
            r#"<DOMOvalObject x="0" y="0" objectWidth="100" objectHeight="100" startAngle="-5" endAngle="90"><fill><SolidColor/></fill></DOMOvalObject>"#,
        ),
        (
            "prim-oval-angbig",
            r#"<DOMOvalObject x="0" y="0" objectWidth="100" objectHeight="100" startAngle="0" endAngle="361"><fill><SolidColor/></fill></DOMOvalObject>"#,
        ),
        // Malformed closePath spelling gates.
        (
            "prim-oval-closebad",
            r#"<DOMOvalObject x="0" y="0" objectWidth="100" objectHeight="100" startAngle="0" endAngle="90" closePath="banana"><fill><SolidColor/></fill></DOMOvalObject>"#,
        ),
        // Non-positive box gates (rectangle, unchanged).
        (
            "prim-rect-bad",
            r#"<DOMRectangleObject x="0" y="0" objectWidth="0" objectHeight="10"><fill><SolidColor/></fill></DOMRectangleObject>"#,
        ),
    ] {
        assert!(
            prim_element(name, inner).shape.is_none(),
            "{name} stays unshaped"
        );
    }
}

#[test]
fn oval_same_start_end_angle_is_full_from_start() {
    // JSFL: if start and end angles are the same, the whole
    // oval is drawn, starting at that angle (45 degrees:
    // center + r*(cos45, sin45) in twips).
    let el = prim_element(
        "prim-oval-full45",
        r#"<DOMOvalObject x="0" y="0" objectWidth="100" objectHeight="100" startAngle="45" endAngle="45"><fill><SolidColor/></fill></DOMOvalObject>"#,
    );
    let shape = el.shape.as_ref().expect("full oval synthesizes");
    let edge = &shape.edges[0];
    let EdgeSegment::MoveTo(mx, my) = edge.segments[0] else {
        panic!("first segment is the arc start move");
    };
    let expect = 1000.0 + 1000.0 * FRAC_1_SQRT_2;
    assert!((mx - expect).abs() < 0.001 && (my - expect).abs() < 0.001);
    let ends = curve_ends(edge);
    let (lx, ly) = ends.last().expect("curves");
    assert!(
        (lx - mx).abs() < 0.001 && (ly - my).abs() < 0.001,
        "loop closes at start: ({lx},{ly}) vs ({mx},{my})"
    );
}
