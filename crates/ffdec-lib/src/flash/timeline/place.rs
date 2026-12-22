// SPDX-License-Identifier: LGPL-3.0-or-later
//! PlaceObject handling of
//! `Timeline.initialize` (split for the
//! layout limit).

use std::collections::HashSet;

use crate::flash::swf::Swf;
use crate::flash::swf_output_stream::SwfOutputStream;
use crate::flash::tags::base::depth_tag::DepthTag;
use crate::flash::tags::base::place_object_type_tag::PlaceObjectTypeTag;
use crate::flash::tags::resolved_tag::ResolvedTag;
use crate::flash::types::color_transform::ColorTransform;
use crate::flash::types::cxform::Cxform;
use crate::flash::types::cxform_with_alpha::CxformWithAlpha;
use crate::flash::types::has_character_id::HasCharacterId;

use super::depth_state::DepthState;
use super::frame::Frame;
use crate::flash::amf::amf3::amf3_value::Amf3Value;
use crate::flash::types::clip_actions::ClipActions;
use crate::flash::types::filters::Filter;
use crate::flash::types::matrix::Matrix;
use crate::flash::types::rgba::Rgba;

/// CXFORM to color transform (Java PO tag
/// read conversion; port getters are stubs,
/// fields carry the terms).
fn cxform_to_color_transform(cxform: &Cxform) -> ColorTransform {
    ColorTransform {
        red_add: cxform.get_red_add(),
        green_add: cxform.get_green_add(),
        blue_add: cxform.get_blue_add(),
        alpha_add: 0,
        red_multi: if cxform.has_mult_terms {
            cxform.red_mult_term
        } else {
            256
        },
        green_multi: if cxform.has_mult_terms {
            cxform.green_mult_term
        } else {
            256
        },
        blue_multi: if cxform.has_mult_terms {
            cxform.blue_mult_term
        } else {
            256
        },
        alpha_multi: 256,
    }
}

fn cxform_with_alpha_to_color_transform(cxform: &CxformWithAlpha) -> ColorTransform {
    let mut ret = cxform_to_color_transform(&Cxform {
        has_add_terms: cxform.has_add_terms,
        has_mult_terms: cxform.has_mult_terms,
        nbits: cxform.nbits,
        red_mult_term: cxform.red_mult_term,
        green_mult_term: cxform.green_mult_term,
        blue_mult_term: cxform.blue_mult_term,
        red_add_term: cxform.red_add_term,
        green_add_term: cxform.green_add_term,
        blue_add_term: cxform.blue_add_term,
    });
    ret.alpha_add = if cxform.has_add_terms {
        cxform.alpha_add_term
    } else {
        0
    };
    ret.alpha_multi = if cxform.has_mult_terms {
        cxform.alpha_mult_term
    } else {
        256
    };
    ret
}

/// Field application of [`place_object`].
fn apply_place_fields(
    state: &mut DepthState,
    swf: &Swf,
    cyclic: &HashSet<i32>,
    full_depths: &mut HashSet<i32>,
    fields: &PlaceFields,
) {
    let (depth, character_id, class_name, .., flag_move, has_image, _, amf_data) = fields;
    let was_occupied = state.character_id != -1 || state.class_name.is_some();
    if *flag_move == was_occupied {
        full_depths.insert(*depth);
        if *character_id != -1 {
            state.character_id = *character_id;
            state.set_has_image(*has_image);
        }
        let mut character = swf.get_character(*character_id);
        if matches!(character, Some(ResolvedTag::DefineSprite(_))) && cyclic.contains(character_id)
        {
            state.character_id = -1;
        }
        if let Some(class) = class_name {
            state.class_name = Some(class.clone());
            character = swf.get_character_by_class(class);
            if matches!(character, Some(ResolvedTag::DefineSprite(_)))
                && cyclic.contains(character_id)
            {
                state.class_name = None;
            }
        }
        state.set_key(true);
        if *flag_move {
            apply_move_fields(state, fields);
        } else {
            apply_fresh_fields(state, fields);
        }
        if let Some(amf) = amf_data {
            state.amf_data = Some(amf.clone());
        }
    }
}

/// Move-flag field application of [`place_object`]:
/// only present fields overwrite the state.
fn apply_move_fields(state: &mut DepthState, fields: &PlaceFields) {
    let (
        _,
        _,
        class_name,
        matrix,
        instance_name,
        color_trans_form,
        clip_actions,
        cache_as_bitmap,
        blend_mode,
        filters,
        ratio,
        clip_depth,
        back_ground_color,
        is_visible,
        _,
        _,
        _,
        _,
    ) = fields;
    if let Some(matrix) = matrix {
        state.matrix = Some(matrix.clone());
    }
    if let Some(name) = instance_name {
        state.instance_name = Some(name.clone());
    }
    if let Some(ct) = color_trans_form {
        state.color_trans_form = Some(ct.clone());
    }
    if let Some(class) = class_name {
        state.class_name = Some(class.clone());
    }
    if let Some(actions) = clip_actions {
        state.clip_actions = Some(actions.clone());
    }
    if *cache_as_bitmap {
        state.set_cache_as_bitmap_flag(true);
    }
    if *blend_mode > 0 {
        state.blend_mode = *blend_mode;
    }
    if let Some(list) = filters {
        state.filters.clone_from(list);
    }
    if *ratio > -1 {
        state.ratio = *ratio;
    }
    if *clip_depth > -1 {
        state.clip_depth = *clip_depth;
    }
    if let Some(bg) = back_ground_color {
        state.back_ground_color = Some(*bg);
    }
    state.set_is_visible(*is_visible);
}

/// Fresh-placement field application of
/// [`place_object`]: fields overwrite wholesale.
fn apply_fresh_fields(state: &mut DepthState, fields: &PlaceFields) {
    let (
        _,
        _,
        _,
        matrix,
        instance_name,
        color_trans_form,
        clip_actions,
        cache_as_bitmap,
        blend_mode,
        filters,
        ratio,
        clip_depth,
        back_ground_color,
        is_visible,
        _,
        _,
        _,
        _,
    ) = fields;
    state.matrix.clone_from(matrix);
    state.instance_name.clone_from(instance_name);
    state.color_trans_form.clone_from(color_trans_form);
    state.set_cache_as_bitmap_flag(*cache_as_bitmap);
    state.blend_mode = *blend_mode;
    match filters {
        Some(list) => state.filters.clone_from(list),
        None => state.filters.clear(),
    }
    state.ratio = *ratio;
    state.clip_actions.clone_from(clip_actions);
    if *cache_as_bitmap {
        state.set_cache_as_bitmap_flag(true);
    }
    if *blend_mode > 0 {
        state.blend_mode = *blend_mode;
    }
    state.clip_depth = *clip_depth;
    state.back_ground_color = *back_ground_color;
    state.set_is_visible(*is_visible);
}

pub(super) fn place_object(
    frame: &mut Frame,
    tag: &ResolvedTag,
    swf: &Swf,
    cyclic: &HashSet<i32>,
    full_depths: &mut HashSet<i32>,
) {
    // Field extraction per variant (Java
    // PlaceObjectTypeTag getters).
    let fields = extract_place(tag, swf.version);
    let depth = fields.0;
    let place_num = fields.16;
    let state = frame.layers.entry(depth).or_insert_with(|| {
        let mut created = DepthState::new(frame.frame, frame.frame);
        created.depth = depth;
        created
    });
    frame.layers_changed = true;
    state.place_object_tag = Some(Box::new(tag.clone()));
    state.place_frame = frame.frame;
    state.min_place_object_num = state.min_place_object_num.max(place_num);

    apply_place_fields(state, swf, cyclic, full_depths, &fields);
}

/// DepthState AMF bytes (Java `DepthState.amfData`
/// is `byte[]`, DepthState.java:114): the typed
/// PlaceObject4 value re-encodes through
/// `write_amf3_object`; an unencodable externalized
/// value yields no bytes (state byte field unset).
fn amf_data_bytes(amf_data: Option<&Amf3Value>, version: i32) -> Option<Vec<u8>> {
    let amf_data = amf_data?;
    let mut sos = SwfOutputStream::new(version, "UTF-8");
    sos.write_amf3_object(amf_data).ok()?;
    Some(sos.finish())
}

/// Extracted place fields (see [`extract_place`]):
/// depth, character id, class name, matrix, instance
/// name, color transform, clip actions, cache-as-bitmap,
/// blend mode, filters, ratio, clip depth, rgba,
/// visible, move flag, has-image, place-object number,
/// morph data.
type PlaceFields = (
    i32,
    i32,
    Option<String>,
    Option<Matrix>,
    Option<String>,
    Option<ColorTransform>,
    Option<ClipActions>,
    bool,
    i32,
    Option<Vec<Option<Filter>>>,
    i32,
    i32,
    Option<Rgba>,
    bool,
    bool,
    bool,
    i32,
    Option<Vec<u8>>,
);

fn extract_place(tag: &ResolvedTag, version: i32) -> PlaceFields {
    match tag {
        ResolvedTag::PlaceObject(po) => (
            po.get_depth(),
            po.get_character_id(),
            po.get_class_name().map(ToString::to_string),
            po.get_matrix().cloned(),
            po.get_instance_name().map(ToString::to_string),
            po.color_transform.as_ref().map(cxform_to_color_transform),
            None,
            po.cache_as_bitmap(),
            po.get_blend_mode(),
            po.get_filters().cloned(),
            po.get_ratio(),
            po.get_clip_depth(),
            None,
            po.is_visible(),
            po.flag_move(),
            po.has_image(),
            po.get_place_object_num(),
            None,
        ),
        ResolvedTag::PlaceObject2(po) => (
            po.get_depth(),
            po.get_character_id(),
            po.get_class_name().map(ToString::to_string),
            po.get_matrix().cloned(),
            po.get_instance_name().map(ToString::to_string),
            po.color_transform
                .as_ref()
                .map(cxform_with_alpha_to_color_transform),
            po.clip_actions.clone(),
            po.cache_as_bitmap(),
            po.get_blend_mode(),
            po.get_filters().cloned(),
            po.get_ratio(),
            po.get_clip_depth(),
            None,
            po.is_visible(),
            po.flag_move(),
            po.has_image(),
            po.get_place_object_num(),
            None,
        ),
        ResolvedTag::PlaceObject3(po) => (
            po.get_depth(),
            po.get_character_id(),
            po.get_class_name().map(ToString::to_string),
            po.get_matrix().cloned(),
            po.get_instance_name().map(ToString::to_string),
            po.color_transform
                .as_ref()
                .map(cxform_with_alpha_to_color_transform),
            po.clip_actions.clone(),
            po.cache_as_bitmap(),
            po.get_blend_mode(),
            po.get_filters().cloned(),
            po.get_ratio(),
            po.get_clip_depth(),
            po.background_color,
            po.is_visible(),
            po.flag_move(),
            po.has_image(),
            po.get_place_object_num(),
            None,
        ),
        ResolvedTag::PlaceObject4(po) => (
            po.get_depth(),
            po.get_character_id(),
            po.get_class_name().map(ToString::to_string),
            po.get_matrix().cloned(),
            po.get_instance_name().map(ToString::to_string),
            po.color_transform
                .as_ref()
                .map(cxform_with_alpha_to_color_transform),
            po.clip_actions.clone(),
            po.cache_as_bitmap(),
            po.get_blend_mode(),
            po.get_filters().cloned(),
            po.get_ratio(),
            po.get_clip_depth(),
            po.background_color,
            po.is_visible(),
            po.flag_move(),
            po.has_image(),
            po.get_place_object_num(),
            amf_data_bytes(po.amf_data.as_ref(), version),
        ),
        _ => (
            -1, -1, None, None, None, None, None, false, 0, None, -1, -1, None, true, false, false,
            0, None,
        ),
    }
}
