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
    // Decoded (conversion succeeds) but alternate: lowering skips it.
    assert!(cubics_edge.decodable);
    assert!(cubics_edge.cubics_raw.is_some());
    // Cubics-only shape: no edges sibling; decodes via cubic
    // conversion (covered in depth by cubics_only_decodes_*).
    let solo = elements[1].shape.as_ref().expect("shape");
    assert!(!solo.edges[0].alternate);
    assert!(solo.edges[0].decodable, "cubics-only edge decodes");
    assert_eq!(
        solo.edges[0].segments.first(),
        Some(&flex_xfl::EdgeSegment::MoveTo(0.0, 0.0))
    );
    assert!(
        solo.edges[0]
            .segments
            .iter()
            .any(|s| matches!(s, flex_xfl::EdgeSegment::CurveTo(..))),
        "cubic converts to quadratic segments"
    );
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

// --- Cubics decoding: independent reference converter --------
// Reference math (defined here, recomputed from the curve):
// inflection params are roots of cross(B'(t), B''(t)) sampled
// at t=0, .5, 1 and solved as a quadratic; split there by de
// Casteljau; fit one quadratic per piece with control
// (3P1+3P2-P0-P3)/4; recursively split at t=.5 while the
// t=.25/.75 deviation exceeds 0.5 twips.

type Pt = (f64, f64);

fn lerp_pt(a: Pt, b: Pt, t: f64) -> Pt {
    (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
}

fn cubic_at(p0: Pt, p1: Pt, p2: Pt, p3: Pt, t: f64) -> Pt {
    let ab = lerp_pt(p0, p1, t);
    let bc = lerp_pt(p1, p2, t);
    let cd = lerp_pt(p2, p3, t);
    lerp_pt(lerp_pt(ab, bc, t), lerp_pt(bc, cd, t), t)
}

fn quad_at(p0: Pt, c: Pt, p2: Pt, t: f64) -> Pt {
    lerp_pt(lerp_pt(p0, c, t), lerp_pt(c, p2, t), t)
}

type RefCubic = (Pt, Pt, Pt, Pt);

fn split_cubic(p0: Pt, p1: Pt, p2: Pt, p3: Pt, t: f64) -> (RefCubic, RefCubic) {
    let ab = lerp_pt(p0, p1, t);
    let bc = lerp_pt(p1, p2, t);
    let cd = lerp_pt(p2, p3, t);
    let left_mid = lerp_pt(ab, bc, t);
    let right_mid = lerp_pt(bc, cd, t);
    let mid = lerp_pt(left_mid, right_mid, t);
    ((p0, ab, left_mid, mid), (mid, right_mid, cd, p3))
}

fn cross2(u: Pt, v: Pt) -> f64 {
    u.0 * v.1 - u.1 * v.0
}

fn derivs(p0: Pt, p1: Pt, p2: Pt, p3: Pt, t: f64) -> (Pt, Pt) {
    let d1 = (
        3.0 * (1.0 - t) * (1.0 - t) * (p1.0 - p0.0)
            + 6.0 * (1.0 - t) * t * (p2.0 - p1.0)
            + 3.0 * t * t * (p3.0 - p2.0),
        3.0 * (1.0 - t) * (1.0 - t) * (p1.1 - p0.1)
            + 6.0 * (1.0 - t) * t * (p2.1 - p1.1)
            + 3.0 * t * t * (p3.1 - p2.1),
    );
    let d2 = (
        6.0 * (1.0 - t) * (p2.0 - 2.0 * p1.0 + p0.0) + 6.0 * t * (p3.0 - 2.0 * p2.0 + p1.0),
        6.0 * (1.0 - t) * (p2.1 - 2.0 * p1.1 + p0.1) + 6.0 * t * (p3.1 - 2.0 * p2.1 + p1.1),
    );
    (d1, d2)
}

fn inflection_ts(p0: Pt, p1: Pt, p2: Pt, p3: Pt) -> Vec<f64> {
    let cross_at = |t: f64| {
        let (d1, d2) = derivs(p0, p1, p2, p3, t);
        cross2(d1, d2)
    };
    let (at0, at_half, at1) = (cross_at(0.0), cross_at(0.5), cross_at(1.0));
    // Quadratic through (0,at0), (.5,at_half), (1,at1):
    // alpha t^2 + beta t + gamma.
    let gamma = at0;
    let beta = 4.0 * at_half - at1 - 3.0 * gamma;
    let alpha = at1 - beta - gamma;
    let mut roots = Vec::new();
    if alpha.abs() > 1e-12 {
        let disc = beta * beta - 4.0 * alpha * gamma;
        if disc >= 0.0 {
            for sign in [-1.0f64, 1.0] {
                let t = (-beta + sign * disc.sqrt()) / (2.0 * alpha);
                if t > 1e-9 && t < 1.0 - 1e-9 {
                    roots.push(t);
                }
            }
        }
    } else if beta.abs() > 1e-12 {
        let t = -gamma / beta;
        if t > 1e-9 && t < 1.0 - 1e-9 {
            roots.push(t);
        }
    }
    roots.sort_by(|x, y| x.partial_cmp(y).unwrap());
    roots.dedup_by(|x, y| (*x - *y).abs() < 1e-9);
    roots
}

fn quad_ctrl(p0: Pt, p1: Pt, p2: Pt, p3: Pt) -> Pt {
    (
        (3.0 * p1.0 + 3.0 * p2.0 - p0.0 - p3.0) / 4.0,
        (3.0 * p1.1 + 3.0 * p2.1 - p0.1 - p3.1) / 4.0,
    )
}

fn fit_ref(p0: Pt, p1: Pt, p2: Pt, p3: Pt, depth: u32, out: &mut Vec<(Pt, Pt)>) {
    let ctrl = quad_ctrl(p0, p1, p2, p3);
    let dev = |t: f64| {
        let a = cubic_at(p0, p1, p2, p3, t);
        let b = quad_at(p0, ctrl, p3, t);
        ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt()
    };
    if depth == 0 || (dev(0.25) <= 0.5 && dev(0.75) <= 0.5) {
        out.push((ctrl, p3));
        return;
    }
    let (l, r) = split_cubic(p0, p1, p2, p3, 0.5);
    fit_ref(l.0, l.1, l.2, l.3, depth - 1, out);
    fit_ref(r.0, r.1, r.2, r.3, depth - 1, out);
}

fn convert_ref(p0: Pt, p1: Pt, p2: Pt, p3: Pt) -> Vec<(Pt, Pt)> {
    // Pieces carry their global parameter range so later roots
    // split the containing piece at its local parameter.
    let mut pieces: Vec<(f64, f64, RefCubic)> = vec![(0.0, 1.0, (p0, p1, p2, p3))];
    for t in inflection_ts(p0, p1, p2, p3) {
        let idx = pieces
            .iter()
            .position(|(a, b, _)| t > *a && t < *b)
            .expect("root inside a piece");
        let (a, b, (q0, q1, q2, q3)) = pieces[idx];
        let (l, r) = split_cubic(q0, q1, q2, q3, (t - a) / (b - a));
        pieces[idx] = (a, t, l);
        pieces.insert(idx + 1, (t, b, r));
    }
    let mut out = Vec::new();
    for (_, _, (a, b, c, d)) in pieces {
        if a == b && b == c && c == d {
            continue;
        }
        fit_ref(a, b, c, d, 24, &mut out);
    }
    out
}

fn cubics_doc(cubics: &str) -> String {
    format!(
        r##"<?xml version="1.0" encoding="utf-8"?>
 <DOMDocument xmlns="http://ns.adobe.com/xfl/2008/">
  <timelines><DOMTimeline name="Main Timeline"><layers>
   <DOMLayer name="Art"><frames>
    <DOMFrame index="0"><elements>
     <DOMShape>
      <fills><FillStyle index="1"><SolidColor color="#FF0000"/></FillStyle></fills>
      <edges><Edge fillStyle1="1" cubics="{cubics}"/></edges>
     </DOMShape>
    </elements></DOMFrame>
   </frames></DOMLayer>
  </layers></DOMTimeline></timelines>
 </DOMDocument>"##
    )
}

fn solo_cubics_edge(name: &str, cubics: &str) -> flex_xfl::ShapeEdge {
    let dir = scratch(name);
    let path = write_zip(&dir, &[("DOMDocument.xml", cubics_doc(cubics).as_bytes())]);
    let pkg = XflPackage::open(&path).unwrap();
    let doc = pkg.parse_document().unwrap();
    let shape = doc.timelines[0].layers[0].frames[0].elements[0]
        .shape
        .as_ref()
        .expect("shape");
    shape.edges[0].clone()
}

fn assert_matches_reference(edge: &flex_xfl::ShapeEdge, p0: Pt, p1: Pt, p2: Pt, p3: Pt) {
    assert!(edge.decodable, "cubics edge must decode");
    let expected = convert_ref(p0, p1, p2, p3);
    let quads: Vec<(Pt, Pt)> = edge
        .segments
        .iter()
        .filter_map(|s| match s {
            flex_xfl::EdgeSegment::CurveTo(cx, cy, x, y) => Some(((*cx, *cy), (*x, *y))),
            flex_xfl::EdgeSegment::MoveTo(..) => None,
            flex_xfl::EdgeSegment::LineTo(..) => panic!("unexpected line segment"),
        })
        .collect();
    assert_eq!(quads.len(), expected.len(), "quad count");
    for (got, want) in quads.iter().zip(&expected) {
        for (g, w) in [(got.0, want.0), (got.1, want.1)] {
            assert!(
                (g.0 - w.0).abs() < 1e-6 && (g.1 - w.1).abs() < 1e-6,
                "quad point {g:?} != reference {w:?}"
            );
        }
    }
    // Endpoints: chain starts at p0 and finishes exactly at p3.
    assert_eq!(
        edge.segments.first(),
        Some(&flex_xfl::EdgeSegment::MoveTo(p0.0, p0.1))
    );
    assert_eq!(quads.last().map(|q| q.1), Some(p3));
}

#[test]
fn cubics_only_decodes_simple_cubic() {
    let edge = solo_cubics_edge("cubics-simple", "!0 0(;1,2 3,4 5,6q0 0Q1 2q3 4);");
    assert_matches_reference(&edge, (0.0, 0.0), (1.0, 2.0), (3.0, 4.0), (5.0, 6.0));
}

#[test]
fn cubics_only_decodes_inflecting_cubic_with_anchor() {
    // S-curve: curvature changes sign -> inflection split.
    let edge = solo_cubics_edge(
        "cubics-inflection",
        "!0 0(0,0;0,100 100,-100 100,0q0 0Q50 0q100 0);",
    );
    assert_matches_reference(
        &edge,
        (0.0, 0.0),
        (0.0, 100.0),
        (100.0, -100.0),
        (100.0, 0.0),
    );
    assert!(
        !inflection_ts((0.0, 0.0), (0.0, 100.0), (100.0, -100.0), (100.0, 0.0)).is_empty(),
        "fixture cubic actually inflects"
    );
}

#[test]
fn cubics_malformed_stays_gated() {
    // Missing end pair in the triple.
    let edge = solo_cubics_edge("cubics-malformed", "!0 0(;1,2 3,4);");
    assert!(!edge.decodable);
    assert!(edge.segments.is_empty());
    // Non-finite token.
    let edge = solo_cubics_edge("cubics-nan", "!0 0(;inf,2 3,4 5,6);");
    assert!(!edge.decodable);
}
