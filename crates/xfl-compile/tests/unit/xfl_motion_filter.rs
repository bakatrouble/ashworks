//! Motion-object filter curve pins : Blur/Glow evaluated channels.

use super::xfl_motion_object::{linear_prop, motion_object, mover_with};
use super::xfl_tween::placements_by_frame;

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
            el.filters = vec![ash_xfl::FilterEntry {
                kind: ash_xfl::FilterKind::Blur(ash_xfl::BlurData {
                    blur_x: Some(2.0),
                    blur_y: Some(5.0),
                    quality: Some(2.0),
                }),
                raw_attrs: std::collections::BTreeMap::new(),
            }];
        }
    }
    let symbols: &'static [ash_xfl::SymbolItem] = Box::leak(symbols.into_boxed_slice());
    let mut lowerer = ash_xfl_compile::Lowerer::new(symbols);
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
fn motion_object_constant_unevaluated_filter_channels_lower() {
    // FFDec writes every filter channel: quality/knockout
    // carry constant `value` attrs (no keyframes) or
    // constant keyframes. Those channels are never
    // evaluated (the authored filter stands), so they
    // must not gate the span.
    let mut quality = linear_prop("DropShadow_Quality", 3.0, 3.0);
    quality.keyframes.clear();
    let mut mo = motion_object(vec![
        linear_prop("DropShadow_BlurX", 2.0, 6.0),
        quality,
        linear_prop("DropShadow_Knockout", 0.0, 0.0),
    ]);
    for p in &mut mo.properties {
        p.ignore_time_map = Some(true);
    }
    let mut symbols = mover_with(mo, 140.0);
    for frame in &mut symbols[1].timeline.as_mut().unwrap().layers[0].frames {
        for el in &mut frame.elements {
            el.filters = vec![ash_xfl::FilterEntry {
                kind: ash_xfl::FilterKind::DropShadow(ash_xfl::DropShadowData {
                    blur_x: Some(2.0),
                    blur_y: Some(5.0),
                    ..ash_xfl::DropShadowData::default()
                }),
                raw_attrs: std::collections::BTreeMap::new(),
            }];
        }
    }
    let symbols: &'static [ash_xfl::SymbolItem] = Box::leak(symbols.into_boxed_slice());
    let mut lowerer = ash_xfl_compile::Lowerer::new(symbols);
    let sprite_id = lowerer
        .symbol_sprite(&symbols[1])
        .expect("dropshadow mover lowers");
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
                        swf::Filter::DropShadowFilter(sh) => Some(sh.blur_x.to_f32()),
                        _ => None,
                    })
            }
            _ => None,
        })
        .collect();
    assert_eq!(blur_xs.len(), 5, "{blur_xs:?}");
    assert!((blur_xs[1] - 3.0).abs() < 0.001, "f1 blur_x {}", blur_xs[1]);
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
            el.filters = vec![ash_xfl::FilterEntry {
                kind: ash_xfl::FilterKind::Glow(ash_xfl::GlowData {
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
    let symbols: &'static [ash_xfl::SymbolItem] = Box::leak(symbols.into_boxed_slice());
    let mut lowerer = ash_xfl_compile::Lowerer::new(symbols);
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
            el.filters = vec![ash_xfl::FilterEntry {
                kind: ash_xfl::FilterKind::AdjustColor(ash_xfl::AdjustColorData {
                    brightness: Some(0.0),
                    contrast: Some(0.0),
                    saturation: Some(0.0),
                    hue: Some(0.0),
                }),
                raw_attrs: std::collections::BTreeMap::new(),
            }];
        }
    }
    let symbols: &'static [ash_xfl::SymbolItem] = Box::leak(symbols.into_boxed_slice());
    let mut lowerer = ash_xfl_compile::Lowerer::new(symbols);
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
