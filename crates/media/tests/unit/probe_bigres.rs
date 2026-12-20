//! Java probe adaptations for `shapes-probe`:
//!
//! * `ShapeBuilder.divideQuad` (`flash/swf/builder/types/ShapeBuilder.java:398-430`,
//!   the De Casteljau midpoint split used by `addCurveSubdivideAware`
//!   `:364-385`) has no standalone Rust API; the port inlines the same
//!   midpoint split in FXG Ellipse lowering (`fxg/lower.rs` `sb_curve`),
//!   observable through the emitted `CurvedEdge` records of a huge ellipse
//!   (subdivision until every delta fits `EdgeRecord.MAX_DELTA_IN_TWIPS`)
//!   and of a degenerate zero-size ellipse.
//! * `FillStyleBuilder.build` (`FillStyleBuilder.java:60-181`) paint
//!   dispatch — solid, linear/radial gradient records capped at 8 with
//!   `(int)Math.rint(255 * ratio)`, single-color linear paint collapsing
//!   to a solid fill (`:102-105`) — through the SVG paint port
//!   (`svg/paint.rs`, `svg/emit.rs`, `swf_gradient`).
//!
//! The probe's solid-color and two-stop cases are already covered by the
//! `svg` / `svg_gradient` suites; pattern paints by `svg_pattern`.

use flex_media::fxg::*;
use flex_media::svg::*;

fn ellipse_curved(sw: &FxgSwf) -> Vec<(i32, i32, i32, i32)> {
    sw.main.shapes[0]
        .shape
        .iter()
        .filter_map(|r| match r {
            swf::ShapeRecord::CurvedEdge {
                control_delta,
                anchor_delta,
            } => Some((
                control_delta.dx.get(),
                control_delta.dy.get(),
                anchor_delta.dx.get(),
                anchor_delta.dy.get(),
            )),
            _ => None,
        })
        .collect()
}

fn ellipse_view(width: u32, height: u32) -> FxgSwf {
    let view = format!(
        "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\"><Ellipse x=\"0\" y=\"0\" width=\"{width}\" height=\"{height}\"><fill><SolidColor color=\"#00FF00\"/></fill></Ellipse></Graphic>"
    );
    fxg_to_swf(view.as_bytes(), 1).expect("ellipse view")
}

#[test]
fn huge_ellipse_subdivides_quad_within_edge_record_limit() {
    // `addCurveSubdivideAware` (`ShapeBuilder.java:359-385`): while any
    // `curveDeltas` (twip `rint` deltas) exceeds `MAX_DELTA_IN_TWIPS`
    // (65535), `divideQuad` splits the curve at its midpoint and both
    // halves recurse. A 100000px-wide ellipse starts far over the limit,
    // so the fixed 16-record cubic approximation must subdivide; every
    // emitted record fits the limit and the closed contour still sums
    // control+anchor deltas to a zero displacement.
    let swf = ellipse_view(100_000, 1_000);
    let curved = ellipse_curved(&swf);
    assert!(
        curved.len() > 16,
        "huge ellipse must subdivide beyond the 16 base records, got {}",
        curved.len()
    );
    for (cdx, cdy, adx, ady) in &curved {
        assert!(
            cdx.abs() <= 65_535
                && cdy.abs() <= 65_535
                && adx.abs() <= 65_535
                && ady.abs() <= 65_535,
            "delta over EdgeRecord limit: cdx={cdx} cdy={cdy} adx={adx} ady={ady}"
        );
    }
    let (mut sx, mut sy) = (0i32, 0i32);
    for (cdx, cdy, adx, ady) in &curved {
        sx += cdx + adx;
        sy += cdy + ady;
    }
    assert_eq!((sx, sy), (0, 0), "closed ellipse displacement");
}

#[test]
fn degenerate_ellipse_emits_only_zero_delta_curves() {
    // Degenerate quad (all points coincident, the probe's second curve):
    // `divideQuad` halves are identical zero deltas, no subdivision
    // triggers, and the ellipse still emits its 16 base curved records.
    let swf = ellipse_view(0, 0);
    let curved = ellipse_curved(&swf);
    assert_eq!(curved.len(), 16);
    assert!(
        curved.iter().all(|d| *d == (0, 0, 0, 0)),
        "degenerate ellipse deltas: {curved:?}"
    );
}

const STOPS10: &str = concat!(
    "<stop offset=\"0\" stop-color=\"#000000\"/>",
    "<stop offset=\"0.111111\" stop-color=\"#000000\"/>",
    "<stop offset=\"0.222222\" stop-color=\"#000000\"/>",
    "<stop offset=\"0.333333\" stop-color=\"#000000\"/>",
    "<stop offset=\"0.444444\" stop-color=\"#000000\"/>",
    "<stop offset=\"0.555556\" stop-color=\"#000000\"/>",
    "<stop offset=\"0.666667\" stop-color=\"#000000\"/>",
    "<stop offset=\"0.777778\" stop-color=\"#000000\"/>",
    "<stop offset=\"0.888889\" stop-color=\"#000000\"/>",
    "<stop offset=\"1\" stop-color=\"#000000\"/>",
);

fn gradient_records(fill: &swf::FillStyle) -> Vec<u8> {
    match fill {
        swf::FillStyle::LinearGradient(g) | swf::FillStyle::RadialGradient(g) => {
            g.records.iter().map(|r| r.ratio).collect()
        }
        swf::FillStyle::FocalGradient { gradient, .. } => {
            gradient.records.iter().map(|r| r.ratio).collect()
        }
        other => panic!("gradient fill expected, got {other:?}"),
    }
}

fn svg_fill(defs: &str, fill_attr: &str) -> swf::FillStyle {
    let svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"10\" height=\"10\"><defs>{defs}</defs><rect width=\"10\" height=\"10\" fill=\"{fill_attr}\"/></svg>"
    );
    let sprite = svg_to_swf(svg.as_bytes(), 1, 1).expect("svg emit");
    sprite.shapes[0].styles.fill_styles[0].clone()
}

#[test]
fn gradient_records_cap_at_eight_with_java_ratios() {
    // `FillStyleBuilder` caps gradient records at the first 8 stops
    // (linear `:113-122`, radial `:149-158`) with ratio
    // `(int)Math.rint(255 * fraction)`: offsets i/9 for i in 0..8 give
    // 0, 28, 57, 85, 113, 142, 170, 198 — the 9th/10th stops drop.
    let expected = vec![0u8, 28, 57, 85, 113, 142, 170, 198];
    let linear = format!(
        "<linearGradient id=\"lg\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"0\">{STOPS10}</linearGradient>"
    );
    assert_eq!(
        gradient_records(&svg_fill(&linear, "url(#lg)")),
        expected,
        "linear"
    );
    let radial = format!(
        "<radialGradient id=\"rg\" cx=\"0.5\" cy=\"0.5\" r=\"0.5\">{STOPS10}</radialGradient>"
    );
    assert_eq!(
        gradient_records(&svg_fill(&radial, "url(#rg)")),
        expected,
        "radial"
    );
}

#[test]
fn three_stop_linear_gradient_ratios_match_fillstylebuilder() {
    // The probe's three-stop `LinearGradientPaint` (ratios 0, 0.5, 1):
    // `(int)Math.rint(255 * 0.5)` is 128, endpoints 0 and 255.
    let fill = svg_fill(
        "<linearGradient id=\"lg\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"0\">\
         <stop offset=\"0\" stop-color=\"white\"/>\
         <stop offset=\"0.5\" stop-color=\"green\"/>\
         <stop offset=\"1\" stop-color=\"blue\"/></linearGradient>",
        "url(#lg)",
    );
    let swf::FillStyle::LinearGradient(g) = &fill else {
        panic!("linear gradient expected, got {fill:?}");
    };
    let got: Vec<(u8, u8, u8, u8)> = g
        .records
        .iter()
        .map(|r| (r.ratio, r.color.r, r.color.g, r.color.b))
        .collect();
    assert_eq!(
        got,
        vec![(0, 255, 255, 255), (128, 0, 128, 0), (255, 0, 0, 255),]
    );
}

#[test]
fn single_stop_linear_gradient_collapses_to_solid() {
    // `FillStyleBuilder` linear branch (`:102-105`): a one-color
    // `LinearGradientPaint` becomes `new FillStyle(color)` — a solid
    // fill, not a one-record gradient.
    let fill = svg_fill(
        "<linearGradient id=\"lg\"><stop offset=\"0\" stop-color=\"#FF0000\"/></linearGradient>",
        "url(#lg)",
    );
    assert_eq!(
        fill,
        swf::FillStyle::Color(swf::Color {
            r: 255,
            g: 0,
            b: 0,
            a: 255,
        })
    );
}
