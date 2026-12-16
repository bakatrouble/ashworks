#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "test expectations round before casting; authored coords are small"
)]
//! Shape-tween lowering tests (FLEX-64 follow-up 13): identical-
//! structure shape spans morph per frame (linear point lerp
//! under the shared eased progress); structure mismatches,
//! style/matrix changes and hinted spans gate. Expected bounds
//! are computed in-test from the authored key points.

use super::xfl::{frame_with, layer_with, shape_element, solid, symbol_with, timeline_with};
use flex_xfl::{EdgeSegment, FillStyleEntry, ShapeEdge, ShapeInterior};

type Pt = (i32, i32);

fn quad_interior(points: [Pt; 4]) -> ShapeInterior {
    let seg = |p: Pt| EdgeSegment::LineTo(f64::from(p.0), f64::from(p.1));
    ShapeInterior {
        matrix: None,
        fills: vec![FillStyleEntry {
            index: 1,
            fill: solid("#FF0000"),
            raw_attrs: std::collections::BTreeMap::new(),
        }],
        strokes: vec![],
        edges: vec![ShapeEdge {
            fill_style_0: 0,
            fill_style_1: 1,
            stroke_style: 0,
            segments: vec![
                EdgeSegment::MoveTo(f64::from(points[0].0), f64::from(points[0].1)),
                seg(points[1]),
                seg(points[2]),
                seg(points[3]),
                seg(points[0]),
            ],
            edges_raw: None,
            cubics_raw: None,
            decodable: true,
            alternate: false,
            raw_attrs: std::collections::BTreeMap::new(),
        }],
    }
}

const START: [Pt; 4] = [(0, 0), (2000, 0), (2000, 1000), (0, 1000)];
const END: [Pt; 4] = [(400, 200), (3200, 200), (3200, 1800), (400, 1800)];

fn morpher_symbol(
    start: flex_xfl::TimelineElement,
    end: flex_xfl::TimelineElement,
    tween_type: &str,
    acceleration: Option<&str>,
) -> flex_xfl::SymbolItem {
    let mut start_frame = frame_with(vec![start], 0, Some(tween_type));
    start_frame.duration = 4;
    if let Some(accel) = acceleration {
        start_frame
            .raw_attrs
            .insert("acceleration".to_string(), accel.to_string());
    }
    let end_frame = frame_with(vec![end], 4, None);
    symbol_with(
        "Morpher",
        timeline_with(vec![layer_with(
            "Art",
            flex_xfl::LayerType::Normal,
            vec![start_frame, end_frame],
        )]),
    )
}

fn quad_element(points: [Pt; 4]) -> flex_xfl::TimelineElement {
    shape_element(quad_interior(points))
}

fn shape_bounds(lowerer: &flex_media::Lowerer<'_>) -> Vec<swf::Rectangle<swf::Twips>> {
    lowerer
        .defs()
        .iter()
        .filter_map(|t| match t {
            swf::Tag::DefineShape(shape) => Some(shape.shape_bounds),
            _ => None,
        })
        .collect()
}

fn expected_bounds(progress: f64) -> (Pt, Pt) {
    let lerp = |s: i32, e: i32| (f64::from(s) + (f64::from(e) - f64::from(s)) * progress) as i32;
    let xs: Vec<i32> = START.iter().zip(END).map(|(s, e)| lerp(s.0, e.0)).collect();
    let ys: Vec<i32> = START.iter().zip(END).map(|(s, e)| lerp(s.1, e.1)).collect();
    (
        (*xs.iter().min().unwrap(), *ys.iter().min().unwrap()),
        (*xs.iter().max().unwrap(), *ys.iter().max().unwrap()),
    )
}

#[test]
fn shape_tween_morphs_identical_structure_per_frame() {
    let symbols = vec![morpher_symbol(
        quad_element(START),
        quad_element(END),
        "shape",
        None,
    )];
    let mut lowerer = flex_media::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_some());
    let bounds = shape_bounds(&lowerer);
    assert_eq!(bounds.len(), 5, "one baked shape per frame incl. keys");
    for (f, rect) in bounds.iter().enumerate() {
        let (min, max) = expected_bounds(f as f64 / 4.0);
        assert_eq!(
            (
                rect.x_min.get(),
                rect.y_min.get(),
                rect.x_max.get(),
                rect.y_max.get()
            ),
            (min.0, min.1, max.0, max.1),
            "frame {f} bounds"
        );
    }
}

#[test]
fn shape_tween_eases_with_acceleration() {
    let symbols = vec![morpher_symbol(
        quad_element(START),
        quad_element(END),
        "shape",
        Some("50"),
    )];
    let mut lowerer = flex_media::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_some());
    let bounds = shape_bounds(&lowerer);
    // t=0.5 -> p = 0.5 - 0.5*0.5*0.5 = 0.375 for span frame 2.
    let (min, max) = expected_bounds(0.375);
    let rect = &bounds[2];
    assert_eq!(
        (
            rect.x_min.get(),
            rect.y_min.get(),
            rect.x_max.get(),
            rect.y_max.get()
        ),
        (min.0, min.1, max.0, max.1)
    );
}

#[test]
fn group_shape_tween_morphs_members() {
    let group = |points: [Pt; 4]| {
        let mut el = quad_element(points);
        el.kind = flex_xfl::ElementKind::Group;
        let member = quad_element(points);
        el.shape = None;
        el.members = vec![member];
        el
    };
    let symbols = vec![morpher_symbol(group(START), group(END), "shape", None)];
    let mut lowerer = flex_media::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_some());
    let bounds = shape_bounds(&lowerer);
    assert_eq!(bounds.len(), 5);
    let (min, max) = expected_bounds(0.5);
    let rect = &bounds[2];
    assert_eq!((rect.x_min.get(), rect.x_max.get()), (min.0, max.0));
}

#[test]
fn mismatched_hinted_and_restyled_shape_tweens_gate() {
    let mut cases: Vec<flex_xfl::SymbolItem> = Vec::new();
    // Structure mismatch: end quad has an extra point.
    let mut pentagon = quad_element(END);
    if let Some(edge) = pentagon.shape.as_mut().and_then(|s| s.edges.first_mut()) {
        edge.segments.push(EdgeSegment::LineTo(400.0, 200.0));
    }
    cases.push(morpher_symbol(quad_element(START), pentagon, "shape", None));
    // Frame-level morph hints gate.
    let mut hinted = morpher_symbol(quad_element(START), quad_element(END), "shape", None);
    hinted.timeline.as_mut().unwrap().layers[0].frames[0].has_morph_hints = true;
    cases.push(hinted);
    // Shape-level hints gate.
    let mut shape_hinted_el = quad_element(START);
    shape_hinted_el.child_names = vec!["hints".to_string()];
    cases.push(morpher_symbol(
        shape_hinted_el,
        quad_element(END),
        "shape",
        None,
    ));
    // Restyle across the span gates (fills must match).
    let mut restyled = quad_element(END);
    restyled.shape.as_mut().unwrap().fills[0].fill = solid("#00FF00");
    cases.push(morpher_symbol(quad_element(START), restyled, "shape", None));
    // Matrix change across the span gates (points morph in one space).
    let mut moved = quad_element(END);
    moved.shape.as_mut().unwrap().matrix = Some(flex_xfl::Matrix2d {
        tx: 10.0,
        ..flex_xfl::Matrix2d::default()
    });
    cases.push(morpher_symbol(quad_element(START), moved, "shape", None));
    for symbol in &cases {
        let symbols = vec![symbol.clone()];
        let mut lowerer = flex_media::Lowerer::new(&symbols);
        assert!(
            lowerer.symbol_sprite(&symbols[0]).is_none(),
            "span on {} must gate",
            symbol.name.as_deref().unwrap_or("?")
        );
    }
}
