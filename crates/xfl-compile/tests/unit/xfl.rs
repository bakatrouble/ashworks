//! Unit tests for `ash_media::xfl` (public API only): DOMShape
//! lowering of solid fills/strokes + decoded edges.

use ash_xfl::{
    EdgeSegment, FillKind, FillStyleEntry, Matrix2d, ShapeEdge, ShapeInterior, StrokeStyleEntry,
};
use ash_xfl_compile::{lower_shape, shape_payload};

pub(super) fn solid(hex: &str) -> FillKind {
    FillKind::Solid {
        color: Some(hex.to_string()),
        alpha: None,
    }
}

pub(super) fn rect_interior() -> ShapeInterior {
    ShapeInterior {
        matrix: Some(Matrix2d {
            tx: 2.15,
            ty: -13.45,
            ..Matrix2d::default()
        }),
        fills: vec![FillStyleEntry {
            index: 1,
            fill: solid("#D6D6D6"),
            raw_attrs: std::collections::BTreeMap::new(),
        }],
        strokes: vec![StrokeStyleEntry {
            index: 1,
            weight: Some(1.0),
            paint: solid("#000000"),
            stroke_raw_attrs: [("scaleMode".to_string(), "normal".to_string())].into(),
            raw_attrs: std::collections::BTreeMap::new(),
        }],
        edges: vec![ShapeEdge {
            fill_style_0: 0,
            fill_style_1: 1,
            stroke_style: 1,
            segments: vec![
                EdgeSegment::MoveTo(0.0, 0.0),
                EdgeSegment::LineTo(906.0, 0.0),
                EdgeSegment::LineTo(906.0, 447.0),
                EdgeSegment::LineTo(0.0, 447.0),
                EdgeSegment::LineTo(0.0, 0.0),
            ],
            edges_raw: None,
            cubics_raw: None,
            decodable: true,
            alternate: false,
            raw_attrs: std::collections::BTreeMap::new(),
        }],
    }
}

#[test]
fn rect_shape_lowers_with_matrix_and_bounds() {
    // Mirrors the measured animtoolsV40 rect: matrix translation
    // (2.15,-13.45)px baked, 1px stroke -> 20 twips, shape bounds
    // expanded by half the stroke width, scaling-strokes flag -> v4.
    let shape = lower_shape(&rect_interior()).expect("lowered");
    assert_eq!(shape.version, 4);
    assert!(shape.flags.contains(swf::ShapeFlag::HAS_SCALING_STROKES));
    assert_eq!(shape.edge_bounds.x_min, swf::Twips::new(43));
    assert_eq!(shape.edge_bounds.y_min, swf::Twips::new(-269));
    assert_eq!(shape.shape_bounds.x_min, swf::Twips::new(33));
    assert_eq!(shape.shape_bounds.y_max, swf::Twips::new(447 - 269 + 10));
    assert_eq!(shape.shape.len(), 5);
    let swf::ShapeRecord::StyleChange(first) = &shape.shape[0] else {
        panic!("first record must be a style change");
    };
    assert_eq!(first.fill_style_1, Some(1));
    assert_eq!(first.line_style, Some(1));
    assert!(shape_payload(&shape).is_some());
}

#[test]
fn plain_shape_lowers_as_version1_without_stroke_expansion() {
    let mut interior = rect_interior();
    interior.matrix = None;
    interior.strokes.clear();
    interior.edges[0].stroke_style = 0;
    let shape = lower_shape(&interior).expect("lowered");
    assert_eq!(shape.version, 1);
    assert_eq!(shape.shape_bounds, shape.edge_bounds);
}

#[test]
fn gradient_and_cubic_interiors_are_gated() {
    let mut interior = rect_interior();
    interior.fills[0].fill = FillKind::LinearGradient {
        spread_method: None,
        interpolation_method: None,
        matrix: None,
        entries: vec![],
    };
    assert!(lower_shape(&interior).is_none());
    let mut interior = rect_interior();
    interior.edges[0].decodable = false;
    interior.edges[0].segments.clear();
    interior.edges[0].cubics_raw = Some("!0 0(;1,2 3,4 5,6q0 0Q1 2q3 4);".to_string());
    assert!(lower_shape(&interior).is_none());
}

#[test]
fn morph_quad_straightens_and_rounds_half_up() {
    // BreathCounter morph segment: control (-56.62, 2.23) from
    // (-42,-5) straightens to a line; fractional anchors round
    // half-up (Java Math.round): -60.5 -> -60, 107.5 -> 108.
    let mut interior = rect_interior();
    interior.edges[0].segments = vec![
        EdgeSegment::MoveTo(-42.0, -5.0),
        EdgeSegment::CurveTo(-57.0 + 97.0 / 256.0, 2.0 + 59.0 / 256.0, -66.0, 5.0),
        EdgeSegment::LineTo(-60.5, 107.5),
    ];
    let shape = lower_shape(&interior).expect("lowered");
    assert_eq!(shape.shape.len(), 3);
    let swf::ShapeRecord::StraightEdge { delta } = &shape.shape[1] else {
        panic!("morph quad must straighten to a line");
    };
    assert_eq!((delta.dx.get(), delta.dy.get()), (-24, 10));
    let swf::ShapeRecord::StraightEdge { delta } = &shape.shape[2] else {
        panic!("expected line");
    };
    assert_eq!((delta.dx.get(), delta.dy.get()), (6, 103));
}

#[test]
fn steep_quad_is_not_straightened() {
    // PleasureCounter segment: perp distance 4.34 > 3.63 stays curved.
    let mut interior = rect_interior();
    interior.edges[0].segments = vec![
        EdgeSegment::MoveTo(165.0, -62.0),
        EdgeSegment::CurveTo(165.0, -42.0, 157.0, -26.0),
    ];
    let shape = lower_shape(&interior).expect("lowered");
    assert!(matches!(
        shape.shape[1],
        swf::ShapeRecord::CurvedEdge { .. }
    ));
}

#[test]
fn mid_edge_moveto_emits_stylechange_move() {
    let mut interior = rect_interior();
    interior.matrix = None;
    interior.edges[0].segments = vec![
        EdgeSegment::MoveTo(0.0, 0.0),
        EdgeSegment::LineTo(10.0, 0.0),
        EdgeSegment::MoveTo(20.0, 5.0),
        EdgeSegment::LineTo(30.0, 5.0),
    ];
    let shape = lower_shape(&interior).expect("lowered");
    let swf::ShapeRecord::StyleChange(second) = &shape.shape[2] else {
        panic!("expected mid-edge style change");
    };
    assert_eq!(
        second.move_to.map(|p| (p.x.get(), p.y.get())),
        Some((20, 5))
    );
    assert!(
        second.fill_style_0.is_none()
            && second.fill_style_1.is_none()
            && second.line_style.is_none()
    );
}

#[test]
fn alternate_cubics_edges_are_skipped() {
    let mut interior = rect_interior();
    let base = shape_payload(&lower_shape(&interior).expect("lowered")).expect("payload");
    interior.edges.push(ShapeEdge {
        fill_style_0: 0,
        fill_style_1: 0,
        stroke_style: 0,
        segments: vec![],
        edges_raw: None,
        cubics_raw: Some("!0 0(;1,2 3,4 5,6q0 0Q1 2q3 4);".to_string()),
        decodable: false,
        alternate: true,
        raw_attrs: std::collections::BTreeMap::new(),
    });
    let with_alt = shape_payload(&lower_shape(&interior).expect("lowered")).expect("payload");
    assert_eq!(with_alt, base);
}

pub(super) fn shape_element(interior: ShapeInterior) -> ash_xfl::TimelineElement {
    ash_xfl::TimelineElement {
        kind: ash_xfl::ElementKind::Shape,
        library_item_ref: None,
        name: None,
        color: None,
        bitmap_item_ref: None,
        matrix: None,
        child_names: vec![],
        text_content: None,
        text: None,
        shape: Some(Box::new(interior)),
        filters: vec![],
        button_actionscript: None,
        clip_actionscript: None,
        members: vec![],
        raw_attrs: std::collections::BTreeMap::new(),
    }
}

pub(super) fn instance_element(reference: &str, matrix: Matrix2d) -> ash_xfl::TimelineElement {
    ash_xfl::TimelineElement {
        kind: ash_xfl::ElementKind::SymbolInstance,
        library_item_ref: Some(reference.to_string()),
        name: Some("inst".to_string()),
        color: Some(ash_xfl::InstanceColor {
            alpha_multiplier: Some(0.5),
            ..Default::default()
        }),
        bitmap_item_ref: None,
        matrix: Some(matrix),
        child_names: vec![],
        text_content: None,
        text: None,
        shape: None,
        filters: vec![],
        button_actionscript: None,
        clip_actionscript: None,
        members: vec![],
        raw_attrs: std::collections::BTreeMap::new(),
    }
}

pub(super) fn frame_with(
    elements: Vec<ash_xfl::TimelineElement>,
    index: usize,
    tween_type: Option<&str>,
) -> ash_xfl::Frame {
    ash_xfl::Frame {
        index,
        duration: 1,
        tween_type: tween_type.map(str::to_string),
        label: None,
        script: None,
        sound_envelope: Vec::new(),
        has_morph_hints: false,
        morph_hints: Vec::new(),
        stored_morph: None,
        motion_object: None,
        elements,
        raw_attrs: std::collections::BTreeMap::new(),
    }
}

pub(super) fn layer_with(
    name: &str,
    layer_type: ash_xfl::LayerType,
    frames: Vec<ash_xfl::Frame>,
) -> ash_xfl::Layer {
    ash_xfl::Layer {
        name: Some(name.to_string()),
        layer_type,
        parent_layer_index: None,
        frames,
        children: vec![],
        raw_attrs: std::collections::BTreeMap::new(),
    }
}

pub(super) fn timeline_with(layers: Vec<ash_xfl::Layer>) -> ash_xfl::Timeline {
    ash_xfl::Timeline {
        name: Some("T".to_string()),
        layers,
        raw_attrs: std::collections::BTreeMap::new(),
    }
}

pub(super) fn symbol_with(name: &str, timeline: ash_xfl::Timeline) -> ash_xfl::SymbolItem {
    ash_xfl::SymbolItem {
        name: Some(name.to_string()),
        symbol_type: ash_xfl::SymbolType::Graphic,
        linkage_attrs: std::collections::BTreeMap::new(),
        scale_grid_corners: None,
        component_params: Vec::new(),
        parameters_xml: None,
        class_properties_xml: None,
        custom_icon: None,
        timeline: Some(timeline),
        raw_attrs: std::collections::BTreeMap::new(),
    }
}

#[test]
fn document_instance_lowers_sprite_and_place() {
    let star = symbol_with(
        "Star",
        timeline_with(vec![layer_with(
            "L",
            ash_xfl::LayerType::Normal,
            vec![frame_with(vec![shape_element(rect_interior())], 0, None)],
        )]),
    );
    let doc = ash_xfl::DomDocument {
        stage: ash_xfl::Stage::default(),
        raw_attrs: std::collections::BTreeMap::new(),
        folders: vec![],
        media: vec![],
        fonts: vec![],
        symbol_includes: vec![],
        timelines: vec![timeline_with(vec![layer_with(
            "Main",
            ash_xfl::LayerType::Normal,
            vec![frame_with(
                vec![instance_element(
                    "Star",
                    Matrix2d {
                        tx: 10.0,
                        ty: 5.0,
                        ..Matrix2d::default()
                    },
                )],
                0,
                None,
            )],
        )])],
    };
    let symbols = vec![star];
    let tags = ash_xfl_compile::lower_document(&doc, &symbols).expect("lowered");
    assert_eq!(tags.len(), 3, "shape, place, showframe (wrapper pruned)");
    let swf::Tag::DefineShape(shape) = &tags[0] else {
        panic!("shape definition expected");
    };
    let swf::Tag::PlaceObject(place) = &tags[1] else {
        panic!("root place expected");
    };
    assert_eq!(place.action, swf::PlaceObjectAction::Place(shape.id));
    assert_eq!(place.depth, 1);
    assert_eq!(place.matrix.unwrap().tx, swf::Twips::new(200));
    assert_eq!(place.matrix.unwrap().ty, swf::Twips::new(100));
    let cx = place.color_transform.expect("cxform");
    assert_eq!(cx.a_multiply, swf::Fixed8::from_f32(0.5));
}

#[test]
fn span_replace_omits_unchanged_matrix() {
    let mut other = rect_interior();
    other.fills[0].fill = solid("#00FF00");
    let symbol = symbol_with(
        "Swap",
        timeline_with(vec![layer_with(
            "L",
            ash_xfl::LayerType::Normal,
            vec![
                frame_with(vec![shape_element(rect_interior())], 0, None),
                frame_with(vec![shape_element(other)], 1, None),
            ],
        )]),
    );
    let symbols = vec![symbol];
    let mut lowerer = ash_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_some());
    let sprite = lowerer
        .defs()
        .iter()
        .find_map(|t| match t {
            swf::Tag::DefineSprite(s) => Some(s),
            _ => None,
        })
        .expect("sprite");
    assert_eq!(sprite.num_frames, 2);
    assert_eq!(sprite.tags.len(), 4);
    let swf::Tag::PlaceObject(replace) = &sprite.tags[2] else {
        panic!("replace expected");
    };
    assert!(matches!(replace.action, swf::PlaceObjectAction::Replace(_)));
    assert!(replace.matrix.is_none());
}

#[test]
fn identical_shapes_dedup_across_symbols() {
    let make = |name: &str| {
        symbol_with(
            name,
            timeline_with(vec![layer_with(
                "L",
                ash_xfl::LayerType::Normal,
                vec![frame_with(vec![shape_element(rect_interior())], 0, None)],
            )]),
        )
    };
    let symbols = vec![make("A"), make("B")];
    let mut lowerer = ash_xfl_compile::Lowerer::new(&symbols);
    let a = lowerer.symbol_sprite(&symbols[0]).expect("a");
    let b = lowerer.symbol_sprite(&symbols[1]).expect("b");
    assert_ne!(a, b);
    let shape_defs = lowerer
        .defs()
        .iter()
        .filter(|t| matches!(t, swf::Tag::DefineShape(_)))
        .count();
    assert_eq!(shape_defs, 1);
}
