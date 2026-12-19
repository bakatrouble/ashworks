#![expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "test expectations round before casting; authored coords are small"
)]
//! Shape-tween lowering tests (FLEX-64 follow-up 13): identical-
//! structure shape spans morph per frame (linear point lerp
//! under the shared eased progress); structure mismatches,
//! style/matrix changes and hinted spans gate. Expected bounds
//! are computed in-test from the authored key points.

use super::xfl::{
    frame_with, instance_element, layer_with, shape_element, solid, symbol_with, timeline_with,
};
use super::xfl_graphic::{graphic_symbol, placed_characters_per_frame};
use flex_xfl::{EdgeSegment, FillStyleEntry, Matrix2d, ShapeEdge, ShapeInterior};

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

fn shape_bounds(lowerer: &flex_xfl_compile::Lowerer<'_>) -> Vec<swf::Rectangle<swf::Twips>> {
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
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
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
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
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
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_some());
    let bounds = shape_bounds(&lowerer);
    assert_eq!(bounds.len(), 5);
    let (min, max) = expected_bounds(0.5);
    let rect = &bounds[2];
    assert_eq!((rect.x_min.get(), rect.x_max.get()), (min.0, max.0));
}

#[test]
fn mismatched_hinted_shape_tweens_gate() {
    let mut cases: Vec<flex_xfl::SymbolItem> = Vec::new();
    // Differing structures no longer gate here: unhinted ones
    // morph via automatic pairing (see `xfl_auto_morph`).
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
    // Solid restyles morph with lerped styles (see
    // `xfl_style_morph`) — not a retained gate.
    // Singular matrix gates (invertible differing matrices morph
    // in document space; see `xfl_matrix_morph`).
    let mut moved = quad_element(END);
    moved.shape.as_mut().unwrap().matrix = Some(flex_xfl::Matrix2d {
        a: 0.0,
        b: 0.0,
        c: 0.0,
        d: 0.0,
        tx: 10.0,
        ty: 0.0,
    });
    cases.push(morpher_symbol(quad_element(START), moved, "shape", None));
    for symbol in &cases {
        let symbols = vec![symbol.clone()];
        let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
        assert!(
            lowerer.symbol_sprite(&symbols[0]).is_none(),
            "span on {} must gate",
            symbol.name.as_deref().unwrap_or("?")
        );
    }
}

#[test]
fn stored_morph_shape_is_publish_inert() {
    // Publish-equivalence pin (FFDec export never writes a
    // stored MorphShape; anicraft's reader ignores it;
    // Phoenix rebuilds from keyframes): a stored computed
    // tween with arbitrary segments changes nothing — the
    // morph still computes from the span keyframes.
    let garbage = flex_xfl::StoredMorph {
        acceleration: Some(50),
        mapping_type: Some("angular vertex".to_string()),
        segments: vec![flex_xfl::StoredMorphSegment {
            start_point_a: Some((999_999.0, 999_999.0)),
            start_point_b: Some((-888_888.0, 0.0)),
            fill_index_1: Some(9),
            fill_index_2: Some(9),
            stroke_index_1: None,
            stroke_index_2: None,
            curves: vec![flex_xfl::StoredMorphCurve {
                control_point_a: Some((1.0, 2.0)),
                anchor_point_a: Some((3.0, 4.0)),
                control_point_b: Some((5.0, 6.0)),
                anchor_point_b: Some((7.0, 8.0)),
                is_line: Some("false".to_string()),
                raw_attrs: std::collections::BTreeMap::new(),
            }],
            raw_attrs: std::collections::BTreeMap::new(),
        }],
        raw_attrs: std::collections::BTreeMap::new(),
    };
    let mut with_stored = morpher_symbol(quad_element(START), quad_element(END), "shape", None);
    with_stored.timeline.as_mut().unwrap().layers[0].frames[0].stored_morph = Some(garbage);
    let plain = morpher_symbol(quad_element(START), quad_element(END), "shape", None);
    let bounds_of = |symbol: &flex_xfl::SymbolItem| {
        let symbols = vec![symbol.clone()];
        let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
        assert!(lowerer.symbol_sprite(&symbols[0]).is_some());
        shape_bounds(&lowerer)
            .iter()
            .map(|r| (r.x_min.get(), r.y_min.get(), r.x_max.get(), r.y_max.get()))
            .collect::<Vec<_>>()
    };
    assert_eq!(bounds_of(&with_stored), bounds_of(&plain));
    // A stored morph on a non-tween frame is likewise inert.
    let mut idle = symbol_with(
        "Idle",
        timeline_with(vec![layer_with(
            "Art",
            flex_xfl::LayerType::Normal,
            vec![frame_with(vec![quad_element(START)], 0, None)],
        )]),
    );
    idle.timeline.as_mut().unwrap().layers[0].frames[0].stored_morph =
        with_stored.timeline.as_ref().unwrap().layers[0].frames[0]
            .stored_morph
            .clone();
    let symbols = vec![idle];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_some());
}

#[test]
fn graphic_loop_shape_span_differing_specs_bake_per_frame() {
    // Differing bakeable specs (f59): interior frames
    // carry the START spec via the interpolated clone
    // (loop+firstFrame=1: frames 1,2,0), the end keyframe
    // carries its OWN authored spec (play once+firstFrame=0
    // at elapsed=duration=3 -> frame 2) — the same
    // computation plain placement of the placed element
    // performs with span_start at the span frame.
    let graphic = graphic_symbol("GSym", &["#FF0000", "#00FF00", "#0000FF"]);
    let inst = |tx: f64, mode: &str, first: &str| {
        let mut inst = instance_element(
            "GSym",
            Matrix2d {
                tx,
                ..Matrix2d::default()
            },
        );
        inst.raw_attrs.insert("loop".to_string(), mode.to_string());
        inst.raw_attrs
            .insert("firstFrame".to_string(), first.to_string());
        inst
    };
    let mut start_frame = frame_with(vec![inst(0.0, "loop", "1")], 0, Some("shape"));
    start_frame.duration = 3;
    let end_frame = frame_with(vec![inst(90.0, "play once", "0")], 3, None);
    let parent = symbol_with(
        "Parent",
        timeline_with(vec![layer_with(
            "L",
            flex_xfl::LayerType::Normal,
            vec![start_frame, end_frame],
        )]),
    );
    let symbols = vec![graphic, parent];
    let leaked: &'static [flex_xfl::SymbolItem] = Box::leak(symbols.into_boxed_slice());
    let mut lowerer = flex_xfl_compile::Lowerer::new(leaked);
    let parent_id = lowerer
        .symbol_sprite(&leaked[1])
        .expect("differing-spec shape self-pair bakes");
    let sequence = placed_characters_per_frame(&lowerer, parent_id);
    assert_eq!(sequence.len(), 4, "{sequence:?}");
    // Frames 1,2,0 pairwise distinct variants.
    assert_ne!(sequence[0], sequence[1]);
    assert_ne!(sequence[1], sequence[2]);
    assert_ne!(sequence[0], sequence[2]);
    // End frame: play-once spec at elapsed 3 -> frame 2
    // variant (== sequence[1]); start spec would give
    // (1+3)%3=1 (== sequence[0]).
    assert_eq!(sequence[3], sequence[1], "end frame uses end spec");
    assert_ne!(sequence[3], sequence[0]);
    // Matrix still interpolates from the clone path.
    let sprite = lowerer
        .defs()
        .iter()
        .find_map(|t| match t {
            swf::Tag::DefineSprite(s) if s.id == parent_id => Some(s),
            _ => None,
        })
        .expect("parent sprite");
    let mut txs = Vec::new();
    let mut current = 0i32;
    for tag in &sprite.tags {
        match tag {
            swf::Tag::PlaceObject(place) if place.depth == 1 => {
                current = place.matrix.map_or(current, |m| m.tx.get());
            }
            swf::Tag::ShowFrame => txs.push(current),
            _ => {}
        }
    }
    assert_eq!(txs, vec![0, 600, 1200, 1800], "tx per frame");
}

#[test]
fn graphic_loop_classic_span_differing_specs_bake() {
    // Classic-span looped self-pair (differing specs):
    // interior frames carry the start spec via the clone
    // (loop+firstFrame=1: 1,2,0), end keyframe its own
    // play-once spec at elapsed=duration (-> frame 2).
    let graphic = graphic_symbol("GSym", &["#FF0000", "#00FF00", "#0000FF"]);
    let inst = |tx: f64, mode: &str, first: &str| {
        let mut inst = instance_element(
            "GSym",
            Matrix2d {
                tx,
                ..Matrix2d::default()
            },
        );
        inst.raw_attrs.insert("loop".to_string(), mode.to_string());
        inst.raw_attrs
            .insert("firstFrame".to_string(), first.to_string());
        inst
    };
    let mut start_frame = frame_with(vec![inst(0.0, "loop", "1")], 0, Some("classic"));
    start_frame.duration = 3;
    let end_frame = frame_with(vec![inst(90.0, "play once", "0")], 3, None);
    let parent = symbol_with(
        "Parent",
        timeline_with(vec![layer_with(
            "L",
            flex_xfl::LayerType::Normal,
            vec![start_frame, end_frame],
        )]),
    );
    let symbols = vec![graphic, parent];
    let leaked: &'static [flex_xfl::SymbolItem] = Box::leak(symbols.into_boxed_slice());
    let mut lowerer = flex_xfl_compile::Lowerer::new(leaked);
    let parent_id = lowerer
        .symbol_sprite(&leaked[1])
        .expect("classic looped pair bakes");
    let sequence = placed_characters_per_frame(&lowerer, parent_id);
    assert_eq!(sequence.len(), 4, "{sequence:?}");
    assert_ne!(sequence[0], sequence[1]);
    assert_ne!(sequence[1], sequence[2]);
    assert_ne!(sequence[0], sequence[2]);
    assert_eq!(sequence[3], sequence[1], "end frame uses end spec");
    assert_ne!(sequence[3], sequence[0]);
}
