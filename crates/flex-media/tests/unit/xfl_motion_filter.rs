//! Motion-object filter curve pins (follow-ups 83-84): Blur/Glow evaluated channels.

use super::xfl_motion_object::{linear_prop, motion_object, mover_with};
use super::xfl_tween::placements_by_frame;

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
            })
            .collect(),
        raw_attrs: std::collections::BTreeMap::new(),
    }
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

#[test]
fn motion_object_glow_filter_curves_evaluate() {
    // Glow_Strength authored percent 100 -> 300:
    // f1 (t=.25) evaluates 150% -> fraction 1.5;
    // Glow_BlurX 2 -> 6 f1 = 3 (Fixed16).
    let mut mo = motion_object(vec![
        linear_prop("Glow_Strength", 100.0, 300.0),
        linear_prop("Glow_BlurX", 2.0, 6.0),
        linear_prop("Glow_Color", 0.0, 0.0),
    ]);
    for p in &mut mo.properties {
        p.ignore_time_map = Some(true);
    }
    let mut symbols = mover_with(mo, 140.0);
    for frame in &mut symbols[1].timeline.as_mut().unwrap().layers[0].frames {
        for el in &mut frame.elements {
            el.filters = vec![flex_xfl::FilterEntry {
                kind: flex_xfl::FilterKind::Glow(flex_xfl::GlowData {
                    blur_x: Some(2.0),
                    blur_y: Some(5.0),
                    strength: Some(1.0),
                    quality: Some(2.0),
                    inner: false,
                    knockout: false,
                    color: Some("#FF0000".to_string()),
                    alpha: Some(1.0),
                }),
                raw_attrs: std::collections::BTreeMap::new(),
            }];
        }
    }
    let symbols: &'static [flex_xfl::SymbolItem] = Box::leak(symbols.into_boxed_slice());
    let mut lowerer = flex_media::Lowerer::new(symbols);
    let sprite_id = lowerer
        .symbol_sprite(&symbols[1])
        .expect("glow mover lowers (probe)");
    let sprite = lowerer
        .defs()
        .iter()
        .find_map(|t| match t {
            swf::Tag::DefineSprite(s) if s.id == sprite_id => Some(s),
            _ => None,
        })
        .expect("mover sprite");
    let glows: Vec<(f32, f32)> = sprite
        .tags
        .iter()
        .filter_map(|t| match t {
            swf::Tag::PlaceObject(p) => {
                p.filters
                    .as_ref()
                    .and_then(|fs| fs.first())
                    .and_then(|f| match f {
                        swf::Filter::GlowFilter(g) => {
                            Some((g.strength.to_f32(), g.blur_x.to_f32()))
                        }
                        _ => None,
                    })
            }
            _ => None,
        })
        .collect();
    assert_eq!(glows.len(), 5, "{glows:?}");
    // bezier lag: evaluated 149.x% -> floor 149 -> 1.49
    // -> Fixed8 381/256.
    assert!(
        (glows[1].0 - 381.0 / 256.0).abs() < 0.001,
        "f1 strength {}",
        glows[1].0
    );
    assert!((glows[1].1 - 3.0).abs() < 0.001, "f1 blur_x {}", glows[1].1);
    assert!(
        (glows[4].0 - 1.0).abs() < 0.001,
        "end authored {}",
        glows[4].0
    );
}

#[test]
fn motion_object_adjustcolor_curves_evaluate() {
    // AdjColor_Brightness 0 -> 40 (integer-percent
    // channels): f1 evaluates 10 -> ColorMatrixFilter
    // brightness term (landed adjust_color mapping).
    let mut mo = motion_object(vec![
        linear_prop("AdjColor_Brightness", 0.0, 40.0),
        linear_prop("AdjColor_Contrast", 0.0, 0.0),
    ]);
    for p in &mut mo.properties {
        p.ignore_time_map = Some(true);
    }
    let mut symbols = mover_with(mo, 140.0);
    for frame in &mut symbols[1].timeline.as_mut().unwrap().layers[0].frames {
        for el in &mut frame.elements {
            el.filters = vec![flex_xfl::FilterEntry {
                kind: flex_xfl::FilterKind::AdjustColor(flex_xfl::AdjustColorData {
                    brightness: Some(0.0),
                    contrast: Some(0.0),
                    saturation: Some(0.0),
                    hue: Some(0.0),
                }),
                raw_attrs: std::collections::BTreeMap::new(),
            }];
        }
    }
    let symbols: &'static [flex_xfl::SymbolItem] = Box::leak(symbols.into_boxed_slice());
    let mut lowerer = flex_media::Lowerer::new(symbols);
    let sprite_id = lowerer
        .symbol_sprite(&symbols[1])
        .expect("adjustcolor mover lowers (probe)");
    let sprite = lowerer
        .defs()
        .iter()
        .find_map(|t| match t {
            swf::Tag::DefineSprite(s) if s.id == sprite_id => Some(s),
            _ => None,
        })
        .expect("mover sprite");
    let mats: Vec<Vec<f32>> = sprite
        .tags
        .iter()
        .filter_map(|t| match t {
            swf::Tag::PlaceObject(p) => {
                p.filters
                    .as_ref()
                    .and_then(|fs| fs.first())
                    .and_then(|f| match f {
                        swf::Filter::ColorMatrixFilter(c) => Some(c.matrix.to_vec()),
                        _ => None,
                    })
            }
            _ => None,
        })
        .collect();
    let offsets: Vec<f32> = mats.iter().map(|m| m[4]).collect();
    assert_eq!(offsets, [0.0, 10.0, 20.0, 30.0, 0.0], "{offsets:?}");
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
    let mut lowerer = flex_media::Lowerer::new(symbols);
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
