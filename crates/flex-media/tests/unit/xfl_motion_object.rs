//! Motion-object span lowering pins: AnimationCore
//! property curves evaluated per frame (bezier keyframe
//! handles in time/value plane, TimeMap progress) into
//! per-frame placements. Expected values are hand-computed
//! from the FFDec `MotionTweenDetector`/`NativeTimeMap`
//! formulas, independently of the implementation.

use super::xfl_tween::{ball_symbol, instance, mover_symbol, placements_by_frame};
use flex_xfl::{MotionKeyframe, MotionObject, MotionProperty, MotionSettings, TimeMap};

fn key(time: f64, anchor: f64, prev: (f64, f64), next: (f64, f64)) -> MotionKeyframe {
    MotionKeyframe {
        time,
        anchor,
        previous: prev,
        next,
    }
}

/// Two-key property at times 0..4000 (span 4 frames at
/// TimeScale 24000) with linear third-handles.
fn linear_prop(id: &str, start: f64, end: f64) -> MotionProperty {
    MotionProperty {
        id: id.to_string(),
        enabled: true,
        ignore_time_map: Some(true),
        time_map_index: None,
        keyframes: vec![
            key(
                0.0,
                start,
                (0.0, start),
                (4000.0 / 3.0, start + (end - start) / 3.0),
            ),
            key(
                4000.0,
                end,
                (-4000.0 / 3.0, end - (end - start) / 3.0),
                (0.0, end),
            ),
        ],
        raw_attrs: std::collections::BTreeMap::new(),
    }
}

fn motion_object(properties: Vec<MotionProperty>) -> MotionObject {
    MotionObject {
        time_scale: 24000.0,
        duration: 4000.0,
        time_maps: vec![],
        settings: MotionSettings::default(),
        properties,
    }
}

fn mover_with(mo: MotionObject, end_tx: f64) -> Vec<flex_xfl::SymbolItem> {
    let start_m = flex_xfl::Matrix2d {
        tx: 100.0,
        ty: 50.0,
        ..Default::default()
    };
    let end_m = flex_xfl::Matrix2d {
        tx: end_tx,
        ty: 50.0,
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

fn lowers(mo: MotionObject, end_tx: f64) -> Vec<Vec<super::xfl_tween::OwnedPlace>> {
    // Leak symbols: the Lowerer borrows them; tests are
    // short-lived and the placement snapshot is owned.
    let symbols: &'static [flex_xfl::SymbolItem] =
        Box::leak(mover_with(mo, end_tx).into_boxed_slice());
    let mut lowerer = flex_media::Lowerer::new(symbols);
    let sprite_id = lowerer.symbol_sprite(&symbols[1]).expect("mover lowers");
    placements_by_frame(&lowerer, sprite_id)
}

#[test]
fn motion_object_position_evaluates_linear_and_boundaries() {
    // Motion_X 0->40, Motion_Y 0->-20 over span 4. Frame 2
    // is the bezier midpoint (linear handles): +20/-10 px.
    // Boundary frames place authored elements as-is.
    let frames = lowers(
        motion_object(vec![
            linear_prop("Motion_X", 0.0, 40.0),
            linear_prop("Motion_Y", 0.0, -20.0),
        ]),
        999.0,
    );
    assert_eq!(frames.len(), 5, "span frames plus the end keyframe");
    let tx = |f: usize| frames[f][0].matrix.expect("matrix").tx.get();
    assert_eq!(tx(0), 2000, "authored start");
    assert_eq!(tx(2), 2400, "midpoint 120px");
    assert_eq!(tx(4), 999 * 20, "authored end");
    assert_eq!(
        frames[2][0].matrix.expect("matrix").ty,
        swf::Twips::new(800)
    );
}

#[test]
fn motion_object_bezier_handles_ease_by_time_plane() {
    // Segment controls (time,value): (0,0) (3000,0)
    // (3000,40) (4000,40). At t=2000 (frame 2) the bezier
    // x(u)=2000 solves u~0.3005 (x(0.3)=1998), and
    // y = 120*(1-u)*u^2 + 40*u^3 ~ 8.65 (hand-computed):
    // tx = (100+8.65)*20 ~ 2173 twips.
    let prop = MotionProperty {
        id: "Motion_X".to_string(),
        enabled: true,
        ignore_time_map: Some(true),
        time_map_index: None,
        keyframes: vec![
            key(0.0, 0.0, (0.0, 0.0), (3000.0, 0.0)),
            key(4000.0, 40.0, (-1000.0, 40.0), (0.0, 40.0)),
        ],
        raw_attrs: std::collections::BTreeMap::new(),
    };
    let frames = lowers(motion_object(vec![prop]), 140.0);
    let tx = frames[2][0].matrix.expect("matrix").tx.get();
    assert!(
        (f64::from(tx) - 2173.0).abs() < 3.0,
        "bezier midpoint tx twips: {tx}"
    );
}

#[test]
fn motion_object_scale_and_rotation_compose() {
    // Scale_X 100->200 (%), Rotation_Z 0->90deg. Frame 2:
    // sx=1.5, theta=45deg -> a=b=1.5*cos45=1.06066.
    // Frame 1: sx=1.25, theta=22.5deg -> a=1.15478.
    let frames = lowers(
        motion_object(vec![
            linear_prop("Scale_X", 100.0, 200.0),
            linear_prop("Rotation_Z", 0.0, 90.0),
        ]),
        100.0,
    );
    let m2 = frames[2][0].matrix.expect("matrix");
    assert!(
        (m2.a.to_f32() - 1.06066).abs() < 0.001,
        "frame2 a {}",
        m2.a.to_f32()
    );
    assert!(
        (m2.b.to_f32() - 1.06066).abs() < 0.001,
        "frame2 b {}",
        m2.b.to_f32()
    );
    let m1 = frames[1][0].matrix.expect("matrix");
    assert!(
        (m1.a.to_f32() - 1.15478).abs() < 0.002,
        "frame1 a {}",
        m1.a.to_f32()
    );
}

#[test]
fn motion_object_skew_x_property_composes() {
    // Skew_X 0->90deg with no rotation: theta_y follows
    // theta_x + skew. Frame 2: theta_y=45deg ->
    // c=-sin45=-0.7071, d=cos45=0.7071, a=1, b=0.
    let frames = lowers(motion_object(vec![linear_prop("Skew_X", 0.0, 90.0)]), 100.0);
    let m = frames[2][0].matrix.expect("matrix");
    assert!((m.a.to_f32() - 1.0).abs() < 0.001, "a {}", m.a.to_f32());
    assert!(m.b.to_f32().abs() < 0.001, "b {}", m.b.to_f32());
    assert!(
        (m.c.to_f32() + std::f32::consts::FRAC_1_SQRT_2).abs() < 0.001,
        "c {}",
        m.c.to_f32()
    );
    assert!(
        (m.d.to_f32() - std::f32::consts::FRAC_1_SQRT_2).abs() < 0.001,
        "d {}",
        m.d.to_f32()
    );
}

#[test]
fn motion_object_timemap_quadratic_progress() {
    // TimeMap Quadratic strength 50: at t=0.25 progress =
    // 0.25 + 0.5*0.25*0.75 = 0.34375 -> Motion_X 13.75px
    // at frame 1 -> tx (100+13.75)*20 = 2275 twips.
    let mut prop = linear_prop("Motion_X", 0.0, 40.0);
    prop.ignore_time_map = Some(false);
    prop.time_map_index = Some(0);
    let mut mo = motion_object(vec![prop]);
    mo.time_maps = vec![TimeMap {
        strength: 50,
        type_name: "Quadratic".to_string(),
        intervals: 0,
    }];
    let frames = lowers(mo, 140.0);
    assert_eq!(frames[1][0].matrix.expect("matrix").tx.get(), 2275);
}

#[test]
fn motion_object_gated_forms_gate() {
    let mut oriented_mo = motion_object(vec![linear_prop("Motion_X", 0.0, 40.0)]);
    oriented_mo.settings.orient_to_path = 1.0;
    for (name, mo) in [
        (
            "skew-y-nonzero",
            motion_object(vec![
                linear_prop("Motion_X", 0.0, 40.0),
                linear_prop("Skew_Y", 0.0, 30.0),
            ]),
        ),
        ("orient-to-path", oriented_mo),
    ] {
        let symbols = mover_with(mo, 140.0);
        let mut lowerer = flex_media::Lowerer::new(&symbols);
        assert!(lowerer.symbol_sprite(&symbols[1]).is_none(), "{name} gates");
    }
    // No motion object payload at all gates (the classic
    // path does not apply to this tween type).
    let mut symbols = mover_with(motion_object(vec![]), 140.0);
    symbols[1].timeline.as_mut().unwrap().layers[0].frames[0].motion_object = None;
    let mut lowerer = flex_media::Lowerer::new(&symbols);
    assert!(
        lowerer.symbol_sprite(&symbols[1]).is_none(),
        "absent payload gates"
    );
}

/// Rule: wave TimeMaps evaluate per FFDec
/// `NativeTimeMap.progress` (Spring :70-77, Bounce/
/// BounceIn :78-102). Span 4 frames, Motion_X 0->40px,
/// start tx 140px: expected twips hand-derived from
/// the Java formulas (frame 1 = t 0.25, frame 2 = 0.5).
#[test]
fn motion_object_wave_timemaps_progress() {
    let cases: [(&str, i32, i32, i32, i32); 3] = [
        // (type, strength, intervals, tx@f1, tx@f2)
        ("Spring", 2, 0, 2710, 2560),
        ("Bounce", 2, 4, 2711, 2711),
        ("BounceIn", 2, 4, 2089, 2356),
    ];
    for (kind, strength, intervals, tx1, tx2) in cases {
        let mut prop = linear_prop("Motion_X", 0.0, 40.0);
        prop.ignore_time_map = Some(false);
        prop.time_map_index = Some(0);
        let mut mo = motion_object(vec![prop]);
        mo.time_maps = vec![TimeMap {
            strength,
            type_name: kind.to_string(),
            intervals,
        }];
        let frames = lowers(mo, 140.0);
        eprintln!(
            "{kind}: lens={:?}",
            frames.iter().map(Vec::len).collect::<Vec<_>>()
        );
        assert_eq!(
            frames[1][0].matrix.expect("matrix").tx.get(),
            tx1,
            "{kind} f1"
        );
        // Identical consecutive matrices emit no new
        // placement (frame holds); read through.
        let held = frames[..=2]
            .iter()
            .rev()
            .find_map(|f| f.first())
            .expect("placement");
        assert_eq!(held.matrix.expect("matrix").tx.get(), tx2, "{kind} f2");
    }
    // Invalid wave params gate (NativeTimeMap ctor).
    for (kind, strength, intervals) in [("Spring", 0, 0), ("Bounce", 2, 0), ("BounceIn", -1, 4)] {
        let mut prop = linear_prop("Motion_X", 0.0, 40.0);
        prop.ignore_time_map = Some(false);
        prop.time_map_index = Some(0);
        let mut mo = motion_object(vec![prop]);
        mo.time_maps = vec![TimeMap {
            strength,
            type_name: kind.to_string(),
            intervals,
        }];
        let symbols = mover_with(mo, 140.0);
        let mut lowerer = flex_media::Lowerer::new(&symbols);
        assert!(
            lowerer.symbol_sprite(&symbols[1]).is_none(),
            "{kind} invalid gates"
        );
    }
}

/// Rule: AdvClr_* percent curves evaluate into the
/// placed clone color transform (multipliers), with
/// the CS6 whole-percent publish quantization for
/// changing percentage channels (FFDec
/// MotionTweenDetector:349-356: floor to whole
/// percent, clip 0..100, round to fixed8 1/256).
/// Offsets carry unquantized. Alpha_Amount absent
/// (no alpha curve) keeps the authored color.
#[test]
fn motion_object_color_curves_evaluate() {
    // A_Pct 50 -> 100 linear handles: f1 (t=1) evaluates
    // 62.5 -> CS6 quantization floor 62% -> round(62*256
    // /100)/256 = 159/256 exactly (pins the rule). f2
    // bezier-lags the midpoint (73-75% window).
    let mut mo = motion_object(vec![linear_prop("AdvClr_A_Pct", 50.0, 100.0)]);
    mo.properties[0].ignore_time_map = Some(true);
    let frames = lowers(mo, 140.0);
    let alpha = |f: usize| frames[f][0].alpha.expect("cxform alpha");
    assert!((alpha(1) - 159.0 / 256.0).abs() < 0.001, "f1 {}", alpha(1));
    let f2 = alpha(2);
    assert!(
        (186.0 / 256.0..=192.0 / 256.0).contains(&f2),
        "f2 in quantized window: {f2}"
    );
}

#[test]
fn motion_object_blur_filter_curves_evaluate() {
    // Blur_BlurX 2 -> 6 linear handles: interior
    // frames evaluate 3,4,5 (Fixed16 rounding); the
    // end keyframe places the authored element (2).
    let mut mo = motion_object(vec![linear_prop("Blur_BlurX", 2.0, 6.0)]);
    mo.properties[0].ignore_time_map = Some(true);
    let mut symbols = mover_with(mo, 140.0);
    for frame in &mut symbols[1].timeline.as_mut().unwrap().layers[0].frames {
        for el in &mut frame.elements {
            el.filters = vec![flex_xfl::FilterEntry {
                kind: flex_xfl::FilterKind::Blur(flex_xfl::BlurData {
                    blur_x: Some(2.0),
                    blur_y: Some(5.0),
                    quality: Some(2.0),
                }),
                raw_attrs: std::collections::BTreeMap::new(),
            }];
        }
    }
    let symbols: &'static [flex_xfl::SymbolItem] = Box::leak(symbols.into_boxed_slice());
    let mut lowerer = flex_media::Lowerer::new(symbols);
    let sprite_id = lowerer
        .symbol_sprite(&symbols[1])
        .expect("blur mover lowers");
    let _frames = placements_by_frame(&lowerer, sprite_id);
    let sprite = lowerer
        .defs()
        .iter()
        .find_map(|t| match t {
            swf::Tag::DefineSprite(s) if s.id == sprite_id => Some(s),
            _ => None,
        })
        .expect("mover sprite");
    let blur_xs: Vec<f32> = sprite
        .tags
        .iter()
        .filter_map(|t| match t {
            swf::Tag::PlaceObject(p) => {
                p.filters
                    .as_ref()
                    .and_then(|fs| fs.first())
                    .and_then(|f| match f {
                        swf::Filter::BlurFilter(b) => Some(b.blur_x.to_f32()),
                        _ => None,
                    })
            }
            _ => None,
        })
        .collect();
    assert_eq!(blur_xs.len(), 5, "{blur_xs:?}");
    for (got, want) in blur_xs.iter().zip([2.0, 3.0, 4.0, 5.0, 2.0]) {
        assert!((got - want).abs() < 0.001, "blur_x {got} != {want}");
    }
}
