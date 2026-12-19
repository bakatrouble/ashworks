//! Motion-object reflection pins (follow-up 90):
//! signed `Scale_Y` evaluates through the
//! reflection folding in `parts_of` (FFDec
//! `ClassicTweenDetector.java:330` sy sign = det
//! sign; `MotionTweenDetector` validation rejects
//! sx<=0 / sy==0 but admits sy<0). Fixture form:
//! FFDec `06_reflection` carries Scale_Y -100 -> -150.

use super::xfl_motion_object::{linear_prop, motion_object};
use super::xfl_tween::{ball_symbol, instance, mover_symbol, placements_by_frame};
use flex_xfl::{Matrix2d, MotionObject};

fn reflected_mover(mo: MotionObject) -> Vec<flex_xfl::SymbolItem> {
    let start_m = Matrix2d {
        tx: 100.0,
        ty: 50.0,
        d: -1.0,
        ..Default::default()
    };
    let end_m = Matrix2d {
        tx: 140.0,
        ty: 50.0,
        d: -1.0,
        ..Default::default()
    };
    let mut mover = mover_symbol(
        instance(start_m, 1.0),
        instance(end_m, 1.0),
        4,
        "motion object",
        None,
    );
    mover.timeline.as_mut().unwrap().layers[0].frames[0].motion_object = Some(mo);
    vec![ball_symbol(), mover]
}

fn lowers_reflected(mo: MotionObject) -> Vec<Vec<super::xfl_tween::OwnedPlace>> {
    let symbols: &'static [flex_xfl::SymbolItem] =
        Box::leak(reflected_mover(mo).into_boxed_slice());
    let mut lowerer = flex_xfl_compile::Lowerer::new(symbols);
    let sprite_id = lowerer
        .symbol_sprite(&symbols[1])
        .expect("reflected mover lowers");
    placements_by_frame(&lowerer, sprite_id)
}

#[test]
fn motion_object_reflected_scale_y_evaluates() {
    // Scale_Y -100 -> -200 (f2 midpoint -150% -> sy -1.5),
    // Motion_X 0 -> 40 (f2 +20px): reflected start kept.
    let frames = lowers_reflected(motion_object(vec![
        linear_prop("Motion_X", 0.0, 40.0),
        linear_prop("Scale_Y", -100.0, -200.0),
    ]));
    let m = frames[2][0].matrix.expect("matrix");
    assert_eq!(m.tx.get(), 2400, "midpoint tx 120px");
    assert!((m.a.to_f32() - 1.0).abs() < 0.001, "a {}", m.a.to_f32());
    assert!((m.d.to_f32() + 1.5).abs() < 0.001, "d {}", m.d.to_f32());
    assert!(m.c.to_f32().abs() < 0.001, "c {}", m.c.to_f32());
}

#[test]
fn motion_object_reflected_base_scale_y_absent() {
    // No Scale_Y property: sy folds from the reflected
    // start matrix (d = -1) and holds through the span.
    let frames = lowers_reflected(motion_object(vec![linear_prop("Motion_X", 0.0, 40.0)]));
    let m = frames[2][0].matrix.expect("matrix");
    assert!((m.d.to_f32() + 1.0).abs() < 0.001, "d {}", m.d.to_f32());
}

#[test]
fn motion_object_scale_sign_gates() {
    // Negative Scale_X and constant-zero Scale_Y gate
    // (FFDec validation rejects sx<=0 and sy==0).
    for (name, mo) in [
        (
            "scale-x-negative",
            motion_object(vec![
                linear_prop("Motion_X", 0.0, 40.0),
                linear_prop("Scale_X", -100.0, -100.0),
            ]),
        ),
        (
            "scale-y-zero",
            motion_object(vec![
                linear_prop("Motion_X", 0.0, 40.0),
                linear_prop("Scale_Y", 0.0, 0.0),
            ]),
        ),
    ] {
        let symbols = reflected_mover(mo);
        let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
        assert!(lowerer.symbol_sprite(&symbols[1]).is_none(), "{name} gates");
    }
}
