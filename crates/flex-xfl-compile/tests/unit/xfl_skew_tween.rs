#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "test expectations round before casting; span/frame counts are tiny"
)]
//! Skew/reflection matrix interpolation (FLEX-64 follow-up
//! 23): matrices outside the slice-13 single-theta fast path
//! (orthogonal, det>0) blend via Phoenix's two-skew Auto
//! decomposition (`transform_blend.cpp` takeApart/putTogether:
//! reflection folds into negative scaleY, skews blend
//! shortest-path). Expected values hand-derived from that
//! pinned rule. Singular/zero-scale keys still gate.

use super::xfl::{
    frame_with, instance_element, layer_with, rect_interior, shape_element, symbol_with,
    timeline_with,
};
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

fn instance(matrix: Matrix2d) -> flex_xfl::TimelineElement {
    instance_element("Ball", matrix)
}

fn mover_symbol(
    start: flex_xfl::TimelineElement,
    end: flex_xfl::TimelineElement,
) -> flex_xfl::SymbolItem {
    let mut start_frame = frame_with(vec![start], 0, Some("motion"));
    start_frame.duration = 4;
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

/// Placement matrices per frame for the mover sprite.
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
fn reflected_instance_tween_blends_through_mirror() {
    // Start mirror-X scale2 (a=-2, d=2, det<0): Phoenix parts
    // sx=2, sy=-2 (sign folded), skewX=skewY=pi. End identity:
    // sx=1, sy=1, skews 0. Mid (p=0.5): sx=1.5, sy=-0.5,
    // skews pi/2 (Auto shortest delta -pi halved).
    // Recompose: a=1.5*cos(pi/2)=0, b=1.5*sin(pi/2)=1.5,
    // c=0.5*sin(pi/2)=0.5, d=-0.5*cos(pi/2)=0.
    let start = Matrix2d {
        a: -2.0,
        b: 0.0,
        c: 0.0,
        d: 2.0,
        tx: 0.0,
        ty: 0.0,
    };
    let symbols = vec![
        ball_symbol(),
        mover_symbol(instance(start), instance(Matrix2d::default())),
    ];
    let frames = frame_matrices(&symbols);
    let mid = &frames[2];
    assert!(close(mid.a.to_f32(), 0.0), "a={}", mid.a.to_f32());
    assert!(close(mid.b.to_f32(), 1.5), "b={}", mid.b.to_f32());
    assert!(close(mid.c.to_f32(), 0.5), "c={}", mid.c.to_f32());
    assert!(close(mid.d.to_f32(), 0.0), "d={}", mid.d.to_f32());
}

#[test]
fn skewed_instance_tween_blends() {
    // Start shear (a=1,c=1,d=1): parts sx=1, skewY=0,
    // sy=sqrt(2), skewX=atan2(-1,1)=-pi/4. End scale2: sx=2,
    // sy=2, skews 0. Mid: sx=1.5, sy=(sqrt(2)+2)/2,
    // skewX=-pi/8, skewY=0. Recompose: a=1.5, b=0,
    // c=-sy*sin(-pi/8), d=sy*cos(pi/8).
    let start = Matrix2d {
        a: 1.0,
        b: 0.0,
        c: 1.0,
        d: 1.0,
        tx: 0.0,
        ty: 0.0,
    };
    let end = Matrix2d {
        a: 2.0,
        b: 0.0,
        c: 0.0,
        d: 2.0,
        tx: 0.0,
        ty: 0.0,
    };
    let symbols = vec![ball_symbol(), mover_symbol(instance(start), instance(end))];
    let frames = frame_matrices(&symbols);
    let mid = &frames[2];
    let sy = f64::midpoint(std::f64::consts::SQRT_2, 2.0);
    let want_c = -sy * (-std::f64::consts::FRAC_PI_8).sin();
    let want_d = sy * std::f64::consts::FRAC_PI_8.cos();
    assert!(close(mid.a.to_f32(), 1.5), "a={}", mid.a.to_f32());
    assert!(close(mid.b.to_f32(), 0.0), "b={}", mid.b.to_f32());
    assert!(
        close(mid.c.to_f32(), want_c),
        "c={} want {want_c}",
        mid.c.to_f32()
    );
    assert!(
        close(mid.d.to_f32(), want_d),
        "d={} want {want_d}",
        mid.d.to_f32()
    );
}

#[test]
fn singular_and_zero_scale_tweens_gate() {
    let identity = Matrix2d::default();
    let zero = Matrix2d {
        a: 0.0,
        b: 0.0,
        c: 0.0,
        d: 0.0,
        tx: 0.0,
        ty: 0.0,
    };
    let zero_sx = Matrix2d {
        a: 0.0,
        b: 0.0,
        c: 0.0,
        d: 1.0,
        tx: 0.0,
        ty: 0.0,
    };
    for (start, end) in [(identity, zero), (zero, identity), (identity, zero_sx)] {
        let symbols = vec![ball_symbol(), mover_symbol(instance(start), instance(end))];
        let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
        assert!(lowerer.symbol_sprite(&symbols[1]).is_none());
    }
}
