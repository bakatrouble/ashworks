// SPDX-License-Identifier: LGPL-3.0-or-later
//! Depth-state element conversion (Java
//! `convertSymbolInstance` / frame depth
//! collapse, `XFLConverter.java:4203-4438` subset).

use crate::flash::xfl::converter::shape::ConvertShapePlanesInputs;
use ash_xfl::{ElementKind, RawAttrs, TimelineElement};

use crate::flash::tags::resolved_tag::ResolvedTag;
use crate::flash::timeline::depth_state::DepthState;
use crate::flash::types::matrix::Matrix;

use super::morph::morph_elements;
use super::{
    SymbolInstanceElementInputs, SymbolInstanceElementOutputs, image_instance_element,
    symbol_instance_element, video_instance_element,
};
use super::{instance_color_from_transform, shape_element};
use crate::flash::xfl::converter::context::Converter;
use crate::flash::xfl::converter::filter_convert::convert_filters;
use crate::flash::xfl::converter::shape::{identity_matrix, matrix_to_2d};

pub(super) fn sprite_rect_wh(converter: &Converter<'_>, sprite: &DefineSpriteTag) -> (f64, f64) {
    // Java DefineSpriteTag.getRect(): union of
    // placed character bounds over the sprite
    // timeline (SpriteTag.getRect).
    let timeline = build_timeline(converter.swf, &sprite.sub_tags, sprite.sprite_id);
    let mut bounds: Option<(i32, i32, i32, i32)> = None;
    let mut visited = std::collections::HashSet::from([sprite.sprite_id]);
    for frame in &timeline.frames {
        for state in frame.layers.values() {
            let Some(rect) = character_bounds(converter, state.character_id, &mut visited) else {
                continue;
            };
            let matrix = state.matrix.clone().unwrap_or_default();
            let corners = [
                matrix.apply_point((rect.0, rect.1)),
                matrix.apply_point((rect.2, rect.1)),
                matrix.apply_point((rect.0, rect.3)),
                matrix.apply_point((rect.2, rect.3)),
            ];
            for (cx, cy) in corners {
                bounds = Some(match bounds {
                    None => (cx, cy, cx, cy),
                    Some((x0, y0, x1, y1)) => (x0.min(cx), y0.min(cy), x1.max(cx), y1.max(cy)),
                });
            }
        }
    }
    match bounds {
        Some((x0, y0, x1, y1)) => (f64::from(x1 - x0), f64::from(y1 - y0)),
        None => (0.0, 0.0),
    }
}

pub(super) fn character_bounds(
    converter: &Converter<'_>,
    character_id: i32,
    visited: &mut std::collections::HashSet<i32>,
) -> Option<(i32, i32, i32, i32)> {
    let tag = converter.swf.get_character(character_id)?;
    let rect_of = |r: &Rect| Some((r.x_min, r.y_min, r.x_max, r.y_max));
    match tag {
        ResolvedTag::DefineShape(t) => rect_of(&t.shape_bounds),
        ResolvedTag::DefineShape2(t) => rect_of(&t.shape_bounds),
        ResolvedTag::DefineShape3(t) => rect_of(&t.shape_bounds),
        ResolvedTag::DefineShape4(t) => rect_of(&t.shape_bounds),
        ResolvedTag::DefineMorphShape(t) => rect_of(&t.start_bounds),
        ResolvedTag::DefineMorphShape2(t) => rect_of(&t.start_bounds),
        ResolvedTag::DefineText(t) => rect_of(&t.text_bounds),
        ResolvedTag::DefineText2(t) => rect_of(&t.text_bounds),
        ResolvedTag::DefineEditText(t) => rect_of(&t.bounds),
        ResolvedTag::DefineVideoStream(t) => Some((0, 0, t.width * 20, t.height * 20)),
        ResolvedTag::DefineBitsLossless(t) => {
            Some((0, 0, t.bitmap_width * 20, t.bitmap_height * 20))
        }
        ResolvedTag::DefineBitsLossless2(t) => {
            Some((0, 0, t.bitmap_width * 20, t.bitmap_height * 20))
        }
        ResolvedTag::DefineSprite(sprite) => {
            if !visited.insert(character_id) {
                return None;
            }
            let timeline = build_timeline(converter.swf, &sprite.sub_tags, sprite.sprite_id);
            let mut bounds: Option<(i32, i32, i32, i32)> = None;
            for frame in &timeline.frames {
                for state in frame.layers.values() {
                    let Some(rect) = character_bounds(converter, state.character_id, visited)
                    else {
                        continue;
                    };
                    let matrix = state.matrix.clone().unwrap_or_default();
                    for (cx, cy) in [
                        matrix.apply_point((rect.0, rect.1)),
                        matrix.apply_point((rect.2, rect.1)),
                        matrix.apply_point((rect.0, rect.3)),
                        matrix.apply_point((rect.2, rect.3)),
                    ] {
                        bounds = Some(match bounds {
                            None => (cx, cy, cx, cy),
                            Some((x0, y0, x1, y1)) => {
                                (x0.min(cx), y0.min(cy), x1.max(cx), y1.max(cy))
                            }
                        });
                    }
                }
            }
            bounds
        }
        _ => None,
    }
}

pub(super) fn shape_elements(
    converter: &mut Converter<'_>,
    character_id: i32,
    mat: &Matrix,
    small: bool,
) -> Vec<TimelineElement> {
    let Some(tag) = converter.swf.get_character(character_id).cloned() else {
        return Vec::new();
    };
    let Some((records, fills, strokes)) = shape_parts(&tag) else {
        return Vec::new();
    };
    let planes = convert_shape_planes(ConvertShapePlanesInputs {
        converter,
        mat,
        shape_num: shape_num(&tag),
        records: &records,
        fills: &fills,
        strokes: &strokes,
        morphshape: false,
        small,
    });
    planes
        .into_iter()
        .map(|plane| shape_element(plane.interior))
        .collect()
}

pub(super) fn depth_elements(
    converter: &mut Converter<'_>,
    state: &DepthState,
) -> Vec<TimelineElement> {
    let character_id = if state.character_id == -1 {
        match &state.class_name {
            Some(class) => converter
                .swf
                .get_character_by_class(class)
                .and_then(character_id)
                .unwrap_or(-1),
            None => -1,
        }
    } else {
        state.character_id
    };
    if character_id == -1 {
        return Vec::new();
    }
    let Some(tag) = converter.swf.get_character(character_id).cloned() else {
        // Undefined character id (invalid SWF):
        // keep the placement visible as a symbol
        // instance placeholder (pre-existing port
        // export behavior).
        let mat = state.matrix.clone().unwrap_or_default();
        return vec![TimelineElement {
            kind: ElementKind::SymbolInstance,
            library_item_ref: Some(converter.symbol_name(character_id, "Symbol")),
            name: state.instance_name.clone(),
            color: None,
            bitmap_item_ref: None,
            matrix: Some(matrix_to_2d(&mat)),
            child_names: Vec::new(),
            text_content: None,
            text: None,
            shape: None,
            filters: Vec::new(),
            button_actionscript: None,
            clip_actionscript: None,
            members: Vec::new(),
            raw_attrs: RawAttrs::new(),
        }];
    };
    let mat = state.matrix.clone().unwrap_or_default();
    let identity = identity_matrix();
    let _ = identity;
    if is_shape(&tag) && converter.non_library_shapes.contains(&character_id) {
        return shape_elements(converter, character_id, &mat, false);
    }
    if is_morph_shape(&tag) && !converter.morph_symbols.contains(character_id) {
        let ratio = if state.ratio == -1 { 0 } else { state.ratio };
        return morph_elements(converter, character_id, &mat, ratio);
    }
    if is_text(&tag) {
        let filters: Vec<Option<Filter>> = state.filters.clone();
        return convert_text_element(
            converter,
            character_id,
            &mat,
            &filters,
            state.instance_name.as_deref(),
        )
        .into_iter()
        .collect();
    }
    if matches!(tag, ResolvedTag::DefineVideoStream(_)) {
        return video_instance_element(
            converter,
            character_id,
            state.instance_name.as_deref(),
            &mat,
        )
        .into_iter()
        .collect();
    }
    if is_image(&tag) {
        return vec![image_instance_element(
            converter,
            character_id,
            state.instance_name.as_deref(),
            &mat,
        )];
    }
    let small = is_shape(&tag) && converter.small_shapes.contains(&character_id);
    vec![symbol_instance_element(
        state.is_visible(),
        small,
        state.clip_actions.as_ref(),
        &SymbolInstanceElementInputs {
            character_id,
            tag: &tag,
            name: state.instance_name.as_deref(),
            matrix: Some(&mat),
            color: state
                .color_trans_form
                .as_ref()
                .map(instance_color_from_transform),
            cache_as_bitmap: state.cache_as_bitmap(),
            blend_mode: state.blend_mode,
            filters: convert_filters(&state.filters),
        },
        &mut SymbolInstanceElementOutputs { converter },
    )]
}

pub(super) use super::depth_collapse::collapse_depth_frames;
use crate::flash::tags::define_sprite_tag::DefineSpriteTag;
use crate::flash::timeline::build_timeline;
use crate::flash::types::filters::filter::Filter;
use crate::flash::types::rect::Rect;
use crate::flash::xfl::converter::character::character_id;
use crate::flash::xfl::converter::character::is_image;
use crate::flash::xfl::converter::character::is_morph_shape;
use crate::flash::xfl::converter::character::is_shape;
use crate::flash::xfl::converter::character::is_text;
use crate::flash::xfl::converter::character::shape_num;
use crate::flash::xfl::converter::shape::convert_shape_planes;
use crate::flash::xfl::converter::shape::shape_parts;
use crate::flash::xfl::converter::text::convert_text_element;
