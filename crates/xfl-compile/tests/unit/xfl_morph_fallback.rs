//! Shape-tween fallback and DefineMorphShape2 coverage:
//! group tweens stay on the per-frame baking path with a
//! recorded fallback reason; non-scaling strokes emit
//! DefineMorphShape2 with the non-scaling flag.

use super::xfl::{frame_with, layer_with, shape_element, solid, symbol_with, timeline_with};
use super::xfl_morph_support::single_morph;
use ash_xfl::{EdgeSegment, FillStyleEntry, ShapeEdge, ShapeInterior};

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

fn quad_element(points: [Pt; 4]) -> ash_xfl::TimelineElement {
    shape_element(quad_interior(points))
}

fn morpher_symbol(
    start: ash_xfl::TimelineElement,
    end: ash_xfl::TimelineElement,
) -> ash_xfl::SymbolItem {
    let mut start_frame = frame_with(vec![start], 0, Some("shape"));
    start_frame.duration = 4;
    let end_frame = frame_with(vec![end], 4, None);
    symbol_with(
        "Morpher",
        timeline_with(vec![layer_with(
            "Art",
            ash_xfl::LayerType::Normal,
            vec![start_frame, end_frame],
        )]),
    )
}

fn shape_bounds(lowerer: &ash_xfl_compile::Lowerer<'_>) -> Vec<swf::Rectangle<swf::Twips>> {
    lowerer
        .defs()
        .iter()
        .filter_map(|t| match t {
            swf::Tag::DefineShape(shape) => Some(shape.shape_bounds),
            _ => None,
        })
        .collect()
}

#[test]
fn group_shape_tween_morphs_members() {
    let group = |points: [Pt; 4]| {
        let mut el = quad_element(points);
        el.kind = ash_xfl::ElementKind::Group;
        let member = quad_element(points);
        el.shape = None;
        el.members = vec![member];
        el
    };
    let symbols = vec![morpher_symbol(group(START), group(END))];
    let mut lowerer = ash_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_some());
    let bounds = shape_bounds(&lowerer);
    assert_eq!(bounds.len(), 5);
    let rect = &bounds[2];
    assert_eq!(
        (rect.x_min.get(), rect.x_max.get()),
        (200, 2600),
        "mid-frame group member bounds"
    );
}

#[test]
fn group_shape_tween_falls_back_with_reason() {
    let group = |points: [Pt; 4]| {
        let mut el = quad_element(points);
        el.kind = ash_xfl::ElementKind::Group;
        let member = quad_element(points);
        el.shape = None;
        el.members = vec![member];
        el
    };
    let symbols = vec![morpher_symbol(group(START), group(END))];
    let mut lowerer = ash_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_some());
    assert!(
        lowerer
            .morph_fallbacks()
            .iter()
            .any(|f| f.reason == ash_xfl_compile::MorphFallbackReason::UnsupportedElement),
        "group fallback recorded with reason"
    );
    assert!(
        lowerer
            .defs()
            .iter()
            .all(|t| !matches!(t, swf::Tag::DefineMorphShape(_))),
        "group tween stays on the baked path"
    );
    assert_eq!(shape_bounds(&lowerer).len(), 5);
}

#[test]
fn non_scaling_stroke_emits_morph_shape2() {
    let mut start = quad_interior(START);
    start.strokes.push(ash_xfl::StrokeStyleEntry {
        index: 1,
        weight: Some(1.0),
        paint: solid("#000000"),
        stroke_raw_attrs: std::collections::BTreeMap::from([(
            "scaleMode".to_string(),
            "none".to_string(),
        )]),
        raw_attrs: std::collections::BTreeMap::new(),
    });
    start.edges[0].stroke_style = 1;
    let mut end = quad_interior(END);
    end.strokes.push(ash_xfl::StrokeStyleEntry {
        index: 1,
        weight: Some(1.0),
        paint: solid("#000000"),
        stroke_raw_attrs: std::collections::BTreeMap::from([(
            "scaleMode".to_string(),
            "none".to_string(),
        )]),
        raw_attrs: std::collections::BTreeMap::new(),
    });
    end.edges[0].stroke_style = 1;
    let symbols = vec![morpher_symbol(shape_element(start), shape_element(end))];
    let mut lowerer = ash_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_some());
    let morph = single_morph(&lowerer);
    assert_eq!(morph.version, 2);
    assert!(
        morph
            .flags
            .contains(swf::DefineMorphShapeFlag::HAS_NON_SCALING_STROKES)
    );
}
