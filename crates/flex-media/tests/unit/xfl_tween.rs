#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "test expectations round before casting; span/frame counts are tiny"
)]
//! Motion-tween lowering tests (FLEX-64 follow-up 12): classic
//! `tweenType="motion"` spans on symbol instances interpolate
//! decomposed matrix + color under shared progress
//! `p = t - (acceleration/100)*t*(1-t)`, shortest-path rotation
//! (FFDec `ClassicTweenDetector` model). Other tween kinds and
//! malformed spans gate. Expected values derive from that rule.

use super::xfl::{
    frame_with, instance_element, layer_with, rect_interior, shape_element, symbol_with,
    timeline_with,
};
use super::xfl_graphic::{graphic_symbol, placed_characters_per_frame};
use flex_xfl::Matrix2d;

pub(super) fn ball_symbol() -> flex_xfl::SymbolItem {
    symbol_with(
        "Ball",
        timeline_with(vec![layer_with(
            "Art",
            flex_xfl::LayerType::Normal,
            vec![frame_with(vec![shape_element(rect_interior())], 0, None)],
        )]),
    )
}

pub(super) fn instance(matrix: Matrix2d, alpha: f64) -> flex_xfl::TimelineElement {
    let mut el = instance_element("Ball", matrix);
    el.color = Some(flex_xfl::InstanceColor {
        alpha_multiplier: Some(alpha),
        ..Default::default()
    });
    el
}

/// Outer symbol whose single layer carries one motion span:
/// start key at 0 (duration = span), end key at `span`.
pub(super) fn mover_symbol(
    start: flex_xfl::TimelineElement,
    end: flex_xfl::TimelineElement,
    span: usize,
    tween_type: &str,
    acceleration: Option<&str>,
) -> flex_xfl::SymbolItem {
    let mut start_frame = frame_with(vec![start], 0, Some(tween_type));
    start_frame.duration = span as u32;
    if let Some(accel) = acceleration {
        start_frame
            .raw_attrs
            .insert("acceleration".to_string(), accel.to_string());
    }
    let end_frame = frame_with(vec![end], span, None);
    symbol_with(
        "Mover",
        timeline_with(vec![layer_with(
            "Move",
            flex_xfl::LayerType::Normal,
            vec![start_frame, end_frame],
        )]),
    )
}

/// Owned placement snapshot (`PlaceObject` itself is not `Clone`).
pub(super) struct OwnedPlace {
    pub(super) matrix: Option<swf::Matrix>,
    pub(super) alpha: Option<f32>,
}

/// Placements grouped by frame (split at each `ShowFrame`).
pub(super) fn placements_by_frame(
    lowerer: &flex_media::Lowerer<'_>,
    sprite_id: u16,
) -> Vec<Vec<OwnedPlace>> {
    let sprite = lowerer
        .defs()
        .iter()
        .find_map(|t| match t {
            swf::Tag::DefineSprite(s) if s.id == sprite_id => Some(s),
            _ => None,
        })
        .expect("mover sprite");
    let mut frames: Vec<Vec<OwnedPlace>> = vec![Vec::new()];
    for tag in &sprite.tags {
        match tag {
            swf::Tag::PlaceObject(p) => {
                let place = p.as_ref();
                frames.last_mut().expect("frame").push(OwnedPlace {
                    matrix: place.matrix,
                    alpha: place.color_transform.map(|ct| ct.a_multiply.to_f32()),
                });
            }
            swf::Tag::ShowFrame => frames.push(Vec::new()),
            _ => {}
        }
    }
    frames.pop();
    frames
}

fn mover_sprite<'a>(
    lowerer: &mut flex_media::Lowerer<'a>,
    symbols: &'a [flex_xfl::SymbolItem],
) -> u16 {
    lowerer.symbol_sprite(&symbols[1]).expect("mover lowers")
}

#[test]
fn motion_tween_interpolates_matrix_and_alpha_linearly() {
    let start_m = Matrix2d {
        a: 1.0,
        b: 0.0,
        c: 0.0,
        d: 1.0,
        tx: 0.0,
        ty: 20.0,
    };
    let end_m = Matrix2d {
        a: 2.0,
        b: 0.0,
        c: 0.0,
        d: 2.0,
        tx: 80.0,
        ty: 60.0,
    };
    let symbols = vec![
        ball_symbol(),
        mover_symbol(
            instance(start_m, 1.0),
            instance(end_m, 0.5),
            4,
            "motion",
            None,
        ),
    ];
    let mut lowerer = flex_media::Lowerer::new(&symbols);
    let sprite_id = mover_sprite(&mut lowerer, &symbols);
    let frames = placements_by_frame(&lowerer, sprite_id);
    assert_eq!(frames.len(), 5, "span frames plus the end keyframe");
    // Independent expectation: linear channel lerp at each frame.
    for (f, places) in frames.iter().enumerate() {
        let t = f as f64 / 4.0;
        let place = &places[0];
        let matrix = place.matrix.expect("placement matrix");
        let tx = (start_m.tx + (end_m.tx - start_m.tx) * t) * 20.0;
        let ty = (start_m.ty + (end_m.ty - start_m.ty) * t) * 20.0;
        let scale = start_m.a + (end_m.a - start_m.a) * t;
        assert_eq!(
            matrix.tx,
            swf::Twips::new(tx.round() as i32),
            "frame {f} tx"
        );
        assert_eq!(
            matrix.ty,
            swf::Twips::new(ty.round() as i32),
            "frame {f} ty"
        );
        assert!(
            (matrix.a.to_f32() - scale as f32).abs() < 0.001,
            "frame {f} scale"
        );
        let alpha = 1.0 + (0.5 - 1.0) * t;
        // Identity alpha at t=0 emits no color transform.
        let got_alpha = place.alpha.unwrap_or(1.0);
        assert!((got_alpha - alpha as f32).abs() < 0.01, "frame {f} alpha");
    }
}

#[test]
fn motion_tween_eases_with_acceleration_progress() {
    let start_m = Matrix2d {
        tx: 0.0,
        ..Matrix2d::default()
    };
    let end_m = Matrix2d {
        tx: 80.0,
        ..Matrix2d::default()
    };
    let symbols = vec![
        ball_symbol(),
        mover_symbol(
            instance(start_m, 1.0),
            instance(end_m, 1.0),
            4,
            "motion",
            Some("50"),
        ),
    ];
    let mut lowerer = flex_media::Lowerer::new(&symbols);
    let sprite_id = mover_sprite(&mut lowerer, &symbols);
    let frames = placements_by_frame(&lowerer, sprite_id);
    // Pinned progress: p = t - (50/100)*t*(1-t); at t=0.5, p=0.375.
    for (f, places) in frames.iter().enumerate() {
        let t = f as f64 / 4.0;
        let p = t - 0.5 * t * (1.0 - t);
        let matrix = places[0].matrix.expect("placement matrix");
        assert_eq!(
            matrix.tx,
            swf::Twips::new((80.0 * p * 20.0).round() as i32),
            "frame {f} eased tx"
        );
    }
}

#[test]
fn motion_tween_rotation_takes_shortest_path() {
    let rot = |deg: f64| {
        let r = deg.to_radians();
        Matrix2d {
            a: r.cos(),
            b: r.sin(),
            c: -r.sin(),
            d: r.cos(),
            tx: 0.0,
            ty: 0.0,
        }
    };
    let symbols = vec![
        ball_symbol(),
        mover_symbol(
            instance(rot(170.0), 1.0),
            instance(rot(-170.0), 1.0),
            4,
            "motion",
            None,
        ),
    ];
    let mut lowerer = flex_media::Lowerer::new(&symbols);
    let sprite_id = mover_sprite(&mut lowerer, &symbols);
    let frames = placements_by_frame(&lowerer, sprite_id);
    // Shortest path 170 -> 190 (=-170+360): midpoint is 180deg, a=-1.
    // A naive lerp would pass through 0deg (a=+1).
    let mid = frames[2][0].matrix.expect("mid matrix");
    assert!(
        (mid.a.to_f32() + 1.0).abs() < 0.001,
        "midpoint rotation is 180deg"
    );
    assert!(mid.b.to_f32().abs() < 0.001, "midpoint sine vanishes");
}

#[test]
fn non_motion_tweens_and_bad_spans_gate() {
    let start_m = Matrix2d::default();
    let end_m = Matrix2d {
        tx: 10.0,
        ..Matrix2d::default()
    };
    let cases: Vec<flex_xfl::SymbolItem> = vec![
        // Classic/shape/motion-object kinds stay gated.
        mover_symbol(
            instance(start_m, 1.0),
            instance(end_m, 1.0),
            4,
            "classic",
            None,
        ),
        mover_symbol(
            instance(start_m, 1.0),
            instance(end_m, 1.0),
            4,
            "shape",
            None,
        ),
        mover_symbol(
            instance(start_m, 1.0),
            instance(end_m, 1.0),
            4,
            "motion object",
            None,
        ),
        // Non-symbol elements cannot tween.
        mover_symbol(
            shape_element(rect_interior()),
            shape_element(rect_interior()),
            4,
            "motion",
            None,
        ),
    ];
    // Identity mismatch across the span gates.
    let mut mismatched_end = instance(end_m, 1.0);
    mismatched_end.library_item_ref = Some("Other".to_string());
    let mut case = mover_symbol(instance(start_m, 1.0), mismatched_end, 4, "motion", None);
    case.name = Some("Mismatched".to_string());
    let mut cases = cases;
    cases.push(case);
    // Missing end keyframe gates.
    let mut orphan_frame = frame_with(vec![instance(start_m, 1.0)], 0, Some("motion"));
    orphan_frame.duration = 4;
    let orphan = symbol_with(
        "Orphan",
        timeline_with(vec![layer_with(
            "Move",
            flex_xfl::LayerType::Normal,
            vec![orphan_frame],
        )]),
    );
    cases.push(orphan);
    for symbol in &cases {
        let symbols = vec![ball_symbol(), symbol.clone()];
        let mut lowerer = flex_media::Lowerer::new(&symbols);
        assert!(
            lowerer.symbol_sprite(&symbols[1]).is_none(),
            "span on {} must gate",
            symbol.name.as_deref().unwrap_or("?")
        );
    }
}

fn looped_grouped(tx: f64, mode: &str, first: &str, depth: usize) -> flex_xfl::TimelineElement {
    let mut inst = instance_element(
        "GSym",
        Matrix2d {
            tx,
            ..Matrix2d::default()
        },
    );
    for (k, v) in [("loop", mode), ("firstFrame", first)] {
        inst.raw_attrs.insert(k.to_string(), v.to_string());
    }
    if depth == 0 {
        return inst;
    }
    let mut group = instance_element("GSym", Matrix2d::default());
    group.kind = flex_xfl::ElementKind::Group;
    group.members = vec![looped_grouped(tx, mode, first, depth - 1)];
    group
}

fn mover_tx(lowerer: &flex_media::Lowerer<'_>, sprite_id: u16) -> Vec<i32> {
    placements_by_frame(lowerer, sprite_id)
        .iter()
        .map(|frame| frame[0].matrix.map_or(0, |m| m.tx.get()))
        .collect()
}

#[test]
#[allow(clippy::type_complexity, reason = "table-driven case tuple")]
fn graphic_loop_shape_span_group_members_bake() {
    // Depth-1 differing specs (f59) and depth-2 equal
    // specs: recursion admits both; variant sequences and
    // composed tx follow the member placements.
    let cases: [(&[&str], usize, &str, &str, &str, &str); 2] = [
        (
            &["#FF0000", "#00FF00", "#0000FF"],
            1,
            "loop",
            "1",
            "play once",
            "0",
        ),
        (&["#FF0000", "#00FF00"], 2, "loop", "1", "loop", "1"),
    ];
    for (colors, depth, mode_a, first_a, mode_b, first_b) in cases {
        let graphic = graphic_symbol("GSym", colors);
        let parent = mover_symbol(
            looped_grouped(0.0, mode_a, first_a, depth),
            looped_grouped(90.0, mode_b, first_b, depth),
            3,
            "shape",
            None,
        );
        let symbols = vec![graphic, parent];
        let mut lowerer = flex_media::Lowerer::new(&symbols);
        let sprite_id = mover_sprite(&mut lowerer, &symbols);
        let sequence = placed_characters_per_frame(&lowerer, sprite_id);
        assert_eq!(sequence.len(), 4, "{sequence:?}");
        assert_ne!(sequence[0], sequence[1]);
        if depth == 1 {
            assert_ne!(sequence[0], sequence[2]);
            assert_ne!(sequence[1], sequence[2]);
            assert_eq!(sequence[3], sequence[1], "end frame uses end spec");
            assert_ne!(sequence[3], sequence[0]);
        } else {
            assert_eq!(sequence[2], sequence[0]);
            assert_eq!(sequence[3], sequence[1]);
        }
        assert_eq!(mover_tx(&lowerer, sprite_id), vec![0, 600, 1200, 1800]);
    }
}

#[test]
fn graphic_loop_shape_span_group_member_plain_end_gates() {
    // End member Plain (loop+firstFrame=0) gates the pair.
    let graphic = graphic_symbol("GSym", &["#FF0000", "#00FF00"]);
    let parent = mover_symbol(
        looped_grouped(0.0, "loop", "1", 1),
        looped_grouped(90.0, "loop", "0", 1),
        3,
        "shape",
        None,
    );
    let symbols = vec![graphic, parent];
    let mut lowerer = flex_media::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[1]).is_none());
}
