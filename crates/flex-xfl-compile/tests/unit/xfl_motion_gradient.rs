//! Motion-object Bevel/Gradient filter curve pins
//! (follow-ups 86-87): numeric + packed/gradient goldens.

use super::xfl_motion_object::{linear_prop, motion_object, mover_with};

fn gradient_prop(id: &str, goldens: &[(f64, Vec<u32>, Vec<u8>)]) -> flex_xfl::MotionProperty {
    flex_xfl::MotionProperty {
        id: id.to_string(),
        enabled: true,
        ignore_time_map: Some(true),
        time_map_index: None,
        keyframes: goldens
            .iter()
            .map(|(time, colors, indexes)| flex_xfl::MotionKeyframe {
                time: *time,
                anchor: 0.0,
                previous: (0.0, 0.0),
                next: (0.0, 0.0),
                color_value: None,
                gradient_colors: Some(colors.clone()),
                gradient_indexes: Some(indexes.clone()),
            })
            .collect(),
        raw_attrs: std::collections::BTreeMap::new(),
    }
}

fn color_prop(id: &str, goldens: &[(f64, u32)]) -> flex_xfl::MotionProperty {
    flex_xfl::MotionProperty {
        id: id.to_string(),
        enabled: true,
        ignore_time_map: Some(true),
        time_map_index: None,
        keyframes: goldens
            .iter()
            .map(|&(time, packed)| flex_xfl::MotionKeyframe {
                time,
                anchor: 0.0,
                previous: (0.0, 0.0),
                next: (0.0, 0.0),
                color_value: Some(packed),
                gradient_colors: None,
                gradient_indexes: None,
            })
            .collect(),
        raw_attrs: std::collections::BTreeMap::new(),
    }
}

#[test]
fn motion_object_bevel_filter_curves_evaluate() {
    // Bevel_BlurX 2 -> 6 (f1=3), Bevel_Strength percent
    // 100 -> 200 (f1 evaluates 125 -> floor 125 -> 1.25
    // bezier lag may give 124 -> 1.24; assert window),
    // Bevel_HilightColor packed step-held.
    let mut mo = motion_object(vec![
        linear_prop("Bevel_BlurX", 2.0, 6.0),
        linear_prop("Bevel_Strength", 100.0, 200.0),
        color_prop(
            "Bevel_HilightColor",
            &[(0.0, 0xFFFF_FFFF), (4000.0, 0xFF00_0000)],
        ),
    ]);
    for p in &mut mo.properties {
        p.ignore_time_map = Some(true);
    }
    let mut symbols = mover_with(mo, 140.0);
    for frame in &mut symbols[1].timeline.as_mut().unwrap().layers[0].frames {
        for el in &mut frame.elements {
            el.filters = vec![flex_xfl::FilterEntry {
                kind: flex_xfl::FilterKind::Bevel(flex_xfl::BevelData {
                    blur_x: Some(2.0),
                    blur_y: Some(5.0),
                    angle: Some(45.0),
                    distance: Some(5.0),
                    strength: Some(1.0),
                    quality: Some(2.0),
                    knockout: false,
                    bevel_type: None,
                    highlight_color: Some("#FFFFFF".to_string()),
                    highlight_alpha: Some(1.0),
                    shadow_color: Some("#000000".to_string()),
                    shadow_alpha: Some(1.0),
                }),
                raw_attrs: std::collections::BTreeMap::new(),
            }];
        }
    }
    let symbols: &'static [flex_xfl::SymbolItem] = Box::leak(symbols.into_boxed_slice());
    let mut lowerer = flex_xfl_compile::Lowerer::new(symbols);
    let sprite_id = lowerer
        .symbol_sprite(&symbols[1])
        .expect("bevel mover lowers (probe)");
    let sprite = lowerer
        .defs()
        .iter()
        .find_map(|t| match t {
            swf::Tag::DefineSprite(s) if s.id == sprite_id => Some(s),
            _ => None,
        })
        .expect("mover sprite");
    let bevels: Vec<(f32, f32, u8)> = sprite
        .tags
        .iter()
        .filter_map(|t| match t {
            swf::Tag::PlaceObject(p) => {
                p.filters
                    .as_ref()
                    .and_then(|fs| fs.first())
                    .and_then(|f| match f {
                        swf::Filter::BevelFilter(b) => {
                            Some((b.strength.to_f32(), b.blur_x.to_f32(), b.highlight_color.r))
                        }
                        _ => None,
                    })
            }
            _ => None,
        })
        .collect();
    assert_eq!(bevels.len(), 5, "{bevels:?}");
    // Wholesale sequence: authored start (strength 1,
    // blur 2, highlight white), interior evaluations,
    // authored end keyframe (strength 1, blur 2).
    let want = [1.0, 317.0 / 256.0, 381.0 / 256.0, 445.0 / 256.0, 1.0];
    for ((got_strength, _got_blur, _), expected) in bevels.iter().zip(want) {
        assert!(
            (got_strength - expected).abs() < 0.001,
            "strength {got_strength} != {expected}"
        );
    }
    let blur_xs: Vec<f32> = bevels.iter().map(|b| b.1).collect();
    for (got, expected) in blur_xs.iter().zip([2.0, 3.0, 4.0, 5.0, 2.0]) {
        assert!((got - expected).abs() < 0.001, "blur_x {got} != {expected}");
    }
    assert!(
        bevels.iter().all(|b| b.2 == 255),
        "highlight stays white: {bevels:?}"
    );
    let _ = sprite_id;
}

#[test]
fn motion_object_gradient_filter_curves_evaluate() {
    // GradientGlow_BlurX 2 -> 6, GradientGlow_Gradient
    // step-held goldens (FFDec writeGradient form):
    // stop0 flips white->black at mid key (t=2000),
    // stop1 fixed black; end keyframe places authored.
    let mut mo = motion_object(vec![
        linear_prop("GradientGlow_BlurX", 2.0, 6.0),
        gradient_prop(
            "GradientGlow_Gradient",
            &[
                (0.0, vec![0xFFFF_FFFF, 0xFF00_0000], vec![0, 255]),
                (2000.0, vec![0xFF00_0000, 0xFF00_0000], vec![0, 255]),
                (4000.0, vec![0xFF00_0000, 0xFF00_0000], vec![0, 255]),
            ],
        ),
    ]);
    for p in &mut mo.properties {
        p.ignore_time_map = Some(true);
    }
    let mut symbols = mover_with(mo, 140.0);
    for frame in &mut symbols[1].timeline.as_mut().unwrap().layers[0].frames {
        for el in &mut frame.elements {
            el.filters = vec![flex_xfl::FilterEntry {
                kind: flex_xfl::FilterKind::GradientGlow(flex_xfl::GradientFilterData {
                    blur_x: Some(2.0),
                    blur_y: Some(5.0),
                    angle: Some(45.0),
                    distance: Some(5.0),
                    strength: Some(1.0),
                    quality: Some(2.0),
                    knockout: false,
                    bevel_type: None,
                    entries: vec![
                        flex_xfl::GradientEntryData {
                            color: Some("#FFFFFF".to_string()),
                            alpha: Some(1.0),
                            ratio: Some(0.0),
                        },
                        flex_xfl::GradientEntryData {
                            color: Some("#000000".to_string()),
                            alpha: Some(1.0),
                            ratio: Some(1.0),
                        },
                    ],
                }),
                raw_attrs: std::collections::BTreeMap::new(),
            }];
        }
    }
    let symbols: &'static [flex_xfl::SymbolItem] = Box::leak(symbols.into_boxed_slice());
    let mut lowerer = flex_xfl_compile::Lowerer::new(symbols);
    let sprite_id = lowerer
        .symbol_sprite(&symbols[1])
        .expect("gradient mover lowers (probe)");
    let sprite = lowerer
        .defs()
        .iter()
        .find_map(|t| match t {
            swf::Tag::DefineSprite(s) if s.id == sprite_id => Some(s),
            _ => None,
        })
        .expect("mover sprite");
    let rows: Vec<(f32, u8, u8)> = sprite
        .tags
        .iter()
        .filter_map(|t| match t {
            swf::Tag::PlaceObject(p) => {
                p.filters
                    .as_ref()
                    .and_then(|fs| fs.first())
                    .and_then(|f| match f {
                        swf::Filter::GradientGlowFilter(g) => {
                            Some((g.blur_x.to_f32(), g.colors[0].color.r, g.colors[0].ratio))
                        }
                        _ => None,
                    })
            }
            _ => None,
        })
        .collect();
    assert_eq!(rows.len(), 5, "{rows:?}");
    for (got, expected) in rows.iter().zip([2.0, 3.0, 4.0, 5.0, 2.0]) {
        assert!(
            (got.0 - expected).abs() < 0.001,
            "blur_x {} != {expected}",
            got.0
        );
    }
    let reds: Vec<u8> = rows.iter().map(|r| r.1).collect();
    assert_eq!(reds, [255, 255, 0, 0, 255], "{reds:?}");
}
