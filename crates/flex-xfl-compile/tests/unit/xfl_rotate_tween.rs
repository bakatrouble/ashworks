#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "test expectations round before casting; span/frame counts are tiny"
)]
//! Directed rotation in classic tweens (FLEX-64 follow-up
//! 25): `motionTweenRotate` clockwise/counter-clockwise
//! (Adobe JSFL spellings) with `motionTweenRotateTimes`
//! extra turns interpolate along the authored direction
//! (Phoenix `blendAngle`: directed delta normalized into
//! the authored half-turn range plus turns*2pi; y-down:
//! clockwise = increasing theta). Auto/absent keeps the
//! shortest path bit-identically. Expected matrices are
//! hand-derived from the pinned delta rule.

use super::xfl::{
    frame_with, instance_element, layer_with, rect_interior, shape_element, symbol_with,
    timeline_with,
};
use super::xfl_graphic::{graphic_symbol, placed_characters_per_frame};
use flex_xfl::Matrix2d;

fn ball_symbol() -> flex_xfl::SymbolItem {
    symbol_with(
        "Ball",
        timeline_with(vec![layer_with(
            "Art",
            flex_xfl::LayerType::Normal,
            vec![frame_with(vec![shape_element(rect_interior())], 0, None)],
        )]),
    )
}

fn rot(deg: f64) -> Matrix2d {
    let r = deg.to_radians();
    Matrix2d {
        a: r.cos(),
        b: r.sin(),
        c: -r.sin(),
        d: r.cos(),
        tx: 0.0,
        ty: 0.0,
    }
}

fn mover_symbol(
    start_deg: f64,
    end_deg: f64,
    rotate: Option<&str>,
    times: Option<&str>,
) -> flex_xfl::SymbolItem {
    let start = instance_element("Ball", rot(start_deg));
    let end = instance_element("Ball", rot(end_deg));
    let mut start_frame = frame_with(vec![start], 0, Some("motion"));
    start_frame.duration = 4;
    if let Some(v) = rotate {
        start_frame
            .raw_attrs
            .insert("motionTweenRotate".to_string(), v.to_string());
    }
    if let Some(v) = times {
        start_frame
            .raw_attrs
            .insert("motionTweenRotateTimes".to_string(), v.to_string());
    }
    let end_frame = frame_with(vec![end], 4, None);
    symbol_with(
        "Mover",
        timeline_with(vec![layer_with(
            "Move",
            flex_xfl::LayerType::Normal,
            vec![start_frame, end_frame],
        )]),
    )
}

fn frame_matrices(symbols: &[flex_xfl::SymbolItem]) -> Vec<swf::Matrix> {
    let mut lowerer = flex_xfl_compile::Lowerer::new(symbols);
    let sprite_id = lowerer.symbol_sprite(&symbols[1]).expect("mover lowers");
    let sprite = lowerer
        .defs()
        .iter()
        .find_map(|t| match t {
            swf::Tag::DefineSprite(s) if s.id == sprite_id => Some(s),
            _ => None,
        })
        .expect("mover sprite");
    let mut frames: Vec<Vec<swf::Matrix>> = vec![Vec::new()];
    for tag in &sprite.tags {
        match tag {
            swf::Tag::PlaceObject(p) => {
                if let Some(m) = p.as_ref().matrix {
                    frames.last_mut().expect("frame").push(m);
                }
            }
            swf::Tag::ShowFrame => frames.push(Vec::new()),
            _ => {}
        }
    }
    frames.pop();
    frames
        .into_iter()
        .map(|f| f.into_iter().next().expect("one placement"))
        .collect()
}

fn close(got: f32, want: f64) -> bool {
    (f64::from(got) - want).abs() < 0.002
}

#[test]
fn clockwise_and_counterclockwise_take_authored_direction() {
    // CW 10deg -> 350deg: directed delta +340deg (not the
    // -20deg shortest path): mid theta = 10 + 170 = 180deg.
    let cw = vec![
        ball_symbol(),
        mover_symbol(10.0, 350.0, Some("clockwise"), None),
    ];
    let mid = frame_matrices(&cw)[2];
    assert!(close(mid.a.to_f32(), -1.0), "cw mid a={}", mid.a.to_f32());
    assert!(close(mid.b.to_f32(), 0.0), "cw mid b={}", mid.b.to_f32());
    // CCW 350deg -> 10deg: directed delta -340deg: mid 180deg.
    let ccw = vec![
        ball_symbol(),
        mover_symbol(350.0, 10.0, Some("counter-clockwise"), None),
    ];
    let mid = frame_matrices(&ccw)[2];
    assert!(close(mid.a.to_f32(), -1.0), "ccw mid a={}", mid.a.to_f32());
    // Auto control (10deg -> 350deg): shortest -20deg, mid 0deg.
    let auto = vec![ball_symbol(), mover_symbol(10.0, 350.0, None, None)];
    let mid = frame_matrices(&auto)[2];
    assert!(close(mid.a.to_f32(), 1.0), "auto mid a={}", mid.a.to_f32());
}

#[test]
fn directed_full_spins_with_times() {
    // Identity -> identity, clockwise times=1: directed
    // delta = 0 + 2pi. Quarter frame theta=pi/2, mid pi.
    let spin = vec![
        ball_symbol(),
        mover_symbol(0.0, 0.0, Some("clockwise"), Some("1")),
    ];
    let frames = frame_matrices(&spin);
    assert!(
        close(frames[1].a.to_f32(), 0.0),
        "q a={}",
        frames[1].a.to_f32()
    );
    assert!(
        close(frames[1].b.to_f32(), 1.0),
        "q b={}",
        frames[1].b.to_f32()
    );
    assert!(
        close(frames[2].a.to_f32(), -1.0),
        "mid a={}",
        frames[2].a.to_f32()
    );
    // Counter-clockwise times=2: delta=-4pi; quarter theta=-pi.
    let spin2 = vec![
        ball_symbol(),
        mover_symbol(0.0, 0.0, Some("counter-clockwise"), Some("2")),
    ];
    let frames = frame_matrices(&spin2);
    assert!(
        close(frames[1].a.to_f32(), -1.0),
        "q a={}",
        frames[1].a.to_f32()
    );
    assert!(
        close(frames[1].b.to_f32(), 0.0),
        "q b={}",
        frames[1].b.to_f32()
    );
}

#[test]
fn clockwise_on_reflected_keys_lands_via_parts() {
    // Mirror-X (a=-1,d=1) -> identity, clockwise: Phoenix
    // parts both skews pi -> 0, directed CW delta +pi each;
    // mid skews 3pi/2, sx=1, sy=0 (lerp -1..1): recompose
    // a=cos(3pi/2)=0, b=sin(3pi/2)=-1, c=d=0.
    let mirror = Matrix2d {
        a: -1.0,
        b: 0.0,
        c: 0.0,
        d: 1.0,
        tx: 0.0,
        ty: 0.0,
    };
    let mut start_frame = frame_with(vec![instance_element("Ball", mirror)], 0, Some("motion"));
    start_frame.duration = 4;
    start_frame
        .raw_attrs
        .insert("motionTweenRotate".to_string(), "clockwise".to_string());
    let end_frame = frame_with(vec![instance_element("Ball", Matrix2d::default())], 4, None);
    let mover = symbol_with(
        "Mover",
        timeline_with(vec![layer_with(
            "Move",
            flex_xfl::LayerType::Normal,
            vec![start_frame, end_frame],
        )]),
    );
    let symbols = vec![ball_symbol(), mover];
    let mid = frame_matrices(&symbols)[2];
    assert!(close(mid.a.to_f32(), 0.0), "a={}", mid.a.to_f32());
    assert!(close(mid.b.to_f32(), -1.0), "b={}", mid.b.to_f32());
    assert!(close(mid.c.to_f32(), 0.0), "c={}", mid.c.to_f32());
    assert!(close(mid.d.to_f32(), 0.0), "d={}", mid.d.to_f32());
}

#[test]
fn malformed_rotation_specs_gate() {
    for (rotate, times) in [
        (Some("banana"), None),
        (Some("cw"), None),
        (Some("clockwise"), Some("-1")),
        (Some("clockwise"), Some("1.5")),
        (Some("clockwise"), Some("many")),
        // rotate=none with an orientation change still gates.
        (Some("none"), None),
    ] {
        let (start_deg, end_deg) = if rotate == Some("none") {
            (0.0, 90.0)
        } else {
            (0.0, 0.0)
        };
        let symbols = vec![
            ball_symbol(),
            mover_symbol(start_deg, end_deg, rotate, times),
        ];
        let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
        assert!(
            lowerer.symbol_sprite(&symbols[1]).is_none(),
            "rotate={rotate:?} times={times:?} must gate"
        );
    }
}

fn looped_parent(
    start: flex_xfl::TimelineElement,
    end: flex_xfl::TimelineElement,
    tween: &str,
    frame_attrs: &[(&str, &str)],
) -> flex_xfl::SymbolItem {
    let mut start_frame = frame_with(vec![start], 0, Some(tween));
    start_frame.duration = 2;
    for (k, v) in frame_attrs {
        start_frame
            .raw_attrs
            .insert((*k).to_string(), (*v).to_string());
    }
    let end_frame = frame_with(vec![end], 2, None);
    symbol_with(
        "Mover",
        timeline_with(vec![layer_with(
            "Move",
            flex_xfl::LayerType::Normal,
            vec![start_frame, end_frame],
        )]),
    )
}

fn looped_inst(matrix: Matrix2d) -> flex_xfl::TimelineElement {
    let mut inst = instance_element("GSym", matrix);
    inst.raw_attrs
        .insert("loop".to_string(), "loop".to_string());
    inst.raw_attrs
        .insert("firstFrame".to_string(), "1".to_string());
    inst
}

#[test]
fn classic_looped_pair_honors_directed_rotation() {
    // Classic looped pair + clockwise spec: the interior
    // clone interpolates directed (170 -> 190 through
    // 180, mid a=-1), not Auto shortest (through 0, a=+1);
    // variant chars cycle 1,0,1 alongside.
    let graphic = graphic_symbol("GSym", &["#FF0000", "#00FF00"]);
    let parent = looped_parent(
        looped_inst(rot(170.0)),
        looped_inst(rot(-170.0)),
        "classic",
        &[("motionTweenRotate", "clockwise")],
    );
    let symbols = vec![graphic, parent];
    let matrices = frame_matrices(&symbols);
    assert_eq!(matrices.len(), 3, "{matrices:?}");
    assert!(
        close(matrices[1].a.to_f32(), -1.0),
        "mid a={:?}",
        matrices[1].a
    );
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    let sprite_id = lowerer
        .symbol_sprite(&symbols[1])
        .expect("classic looped mover lowers");
    let sequence = placed_characters_per_frame(&lowerer, sprite_id);
    assert_eq!(sequence.len(), 3, "{sequence:?}");
    assert_ne!(sequence[0], sequence[1]);
    assert_eq!(sequence[2], sequence[0]);
}

#[test]
fn classic_looped_pair_scale_false_gates() {
    // motionTweenScale=false + scale change gates a
    // classic looped pair exactly as in shape spans
    // (validate_pair identity via the looped branch).
    let graphic = graphic_symbol("GSym", &["#FF0000", "#00FF00"]);
    let scaled = |a: f64| {
        looped_inst(Matrix2d {
            a,
            ..Matrix2d::default()
        })
    };
    let parent = looped_parent(
        scaled(1.0),
        scaled(2.0),
        "classic",
        &[("motionTweenScale", "false")],
    );
    let symbols = vec![graphic, parent];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[1]).is_none());
}

#[test]
fn classic_hinted_looped_pair_gates() {
    // Hints are the shape-morph route (shape leaves
    // only): a hinted classic looped pair gates there.
    let graphic = graphic_symbol("GSym", &["#FF0000", "#00FF00"]);
    let mut parent = looped_parent(
        looped_inst(Matrix2d::default()),
        looped_inst(Matrix2d {
            tx: 90.0,
            ..Matrix2d::default()
        }),
        "classic",
        &[],
    );
    parent.timeline.as_mut().unwrap().layers[0].frames[0].has_morph_hints = true;
    let symbols = vec![graphic, parent];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[1]).is_none());
}
