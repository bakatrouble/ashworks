// SPDX-License-Identifier: LGPL-3.0-or-later
//! Graphic shape symbol timelines (Java
//! `convertShape` useLayers path for library
//! graphic symbols; split from `library` for
//! the layout limit).

use crate::flash::xfl::converter::shape::ConvertShapePlanesInputs;
use ash_xfl::{Layer, RawAttrs};

use super::timeline::KEY_MODE_SHAPE_LAYERS;

use crate::flash::tags::resolved_tag::ResolvedTag;
use crate::flash::xfl::converter::context::Converter;

pub(super) fn graphic_symbol_timeline(
    converter: &mut Converter<'_>,
    character_id: i32,
    tag: &ResolvedTag,
) -> ash_xfl::Timeline {
    let Some((records, fills, strokes)) = super::shape::shape_parts(tag) else {
        return ash_xfl::Timeline {
            name: None,
            layers: Vec::new(),
            raw_attrs: RawAttrs::new(),
        };
    };
    let small = converter.small_shapes.contains(&character_id);
    let mat = super::shape::identity_matrix();
    let planes = super::shape::convert_shape_planes(ConvertShapePlanesInputs {
        converter,
        mat: &mat,
        shape_num: super::character::shape_num(tag),
        records: &records,
        fills: &fills,
        strokes: &strokes,
        morphshape: false,
        small,
    });
    // Layers in reverse document order (Java
    // convertShape useLayers=true).
    let mut layers = Vec::new();
    for (i, plane) in planes.iter().rev().enumerate() {
        let mut element = super::timeline::shape_element_pub(plane.interior.clone());
        let _ = &mut element;
        layers.push(Layer {
            name: Some(format!("Layer {}", i + 1)),
            layer_type: ash_xfl::LayerType::Normal,
            parent_layer_index: None,
            frames: vec![ash_xfl::Frame {
                index: 0,
                duration: 1,
                tween_type: None,
                label: None,
                script: None,
                sound_envelope: Vec::new(),
                has_morph_hints: false,
                morph_hints: Vec::new(),
                stored_morph: None,
                motion_object: None,
                elements: vec![element],
                raw_attrs: RawAttrs::from([
                    ("motionTweenScale".to_string(), "false".to_string()),
                    ("keyMode".to_string(), KEY_MODE_SHAPE_LAYERS.to_string()),
                ]),
            }],
            children: Vec::new(),
            raw_attrs: RawAttrs::new(),
        });
    }
    ash_xfl::Timeline {
        name: Some(converter.symbol_name_full(character_id, "Symbol", false)),
        layers,
        raw_attrs: RawAttrs::from([("currentFrame".to_string(), "0".to_string())]),
    }
}
