// SPDX-License-Identifier: LGPL-3.0-or-later
//! Wrapped-morph library timelines (Java
//! `MorphShapeSymbols.timeline`, lines 128-144):
//! one frame per visible ratio, in profile order.

use flex_xfl::RawAttrs;

use super::context::Converter;

/// Wrapper timeline for a wrapped morph
/// (Java `MorphShapeSymbols.timeline`): one
/// frame per visible ratio, in profile order.
pub(super) fn morph_wrapper_timeline(
    converter: &mut Converter<'_>,
    character_id: i32,
) -> flex_xfl::Timeline {
    let identity = super::shape::identity_matrix();
    let profile = converter
        .morph_symbols
        .profile(character_id)
        .cloned()
        .unwrap_or_default();
    let frames = profile
        .frames
        .iter()
        .map(|(ratio, index)| flex_xfl::Frame {
            index: *index,
            duration: 1,
            tween_type: None,
            label: None,
            script: None,
            sound_envelope: Vec::new(),
            has_morph_hints: false,
            morph_hints: Vec::new(),
            stored_morph: None,
            motion_object: None,
            elements: super::timeline::morph_elements_pub(
                converter,
                character_id,
                &identity,
                *ratio,
            ),
            raw_attrs: RawAttrs::from([(
                "keyMode".to_string(),
                super::timeline::KEY_MODE_NORMAL.to_string(),
            )]),
        })
        .collect();
    flex_xfl::Timeline {
        name: Some(converter.symbol_name_full(character_id, "Symbol", false)),
        layers: vec![flex_xfl::Layer {
            name: Some("Layer 1".to_string()),
            layer_type: flex_xfl::LayerType::Normal,
            parent_layer_index: None,
            frames,
            children: Vec::new(),
            raw_attrs: RawAttrs::from([("color".to_string(), converter.next_outline_color())]),
        }],
        raw_attrs: RawAttrs::from([("currentFrame".to_string(), "0".to_string())]),
    }
}
