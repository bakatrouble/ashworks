// SPDX-License-Identifier: LGPL-3.0-or-later
//! `getData`/`getDataNoScript` writers: place
//! family (Java per-tag writers; citations
//! inline). PlaceObject4 AMF data re-encodes
//! through `write_amf3_object` like Java
//! (PlaceObject4Tag.java:458-464).

use crate::flash::swf_output_stream::{SwfOutputException, SwfOutputResult, SwfOutputStream};
use crate::flash::tags::place_image_private_tag::PlaceImagePrivateTag;
use crate::flash::tags::place_object_tag::PlaceObjectTag;
use crate::flash::tags::place_object2_tag::PlaceObject2Tag;
use crate::flash::tags::place_object3_tag::PlaceObject3Tag;
use crate::flash::tags::place_object4_tag::PlaceObject4Tag;

/// PlaceObjectTag.getData (:98).
pub fn write_place_object(tag: &PlaceObjectTag, sos: &mut SwfOutputStream) -> SwfOutputResult<()> {
    sos.write_ui16(tag.character_id)?;
    sos.write_ui16(tag.depth)?;
    sos.write_matrix(&tag.matrix)?;
    if let Some(cxform) = &tag.color_transform {
        sos.write_cxform(cxform)?;
    }
    Ok(())
}

/// PlaceObject2Tag.getData (:232).
pub fn write_place_object2(
    tag: &PlaceObject2Tag,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    write_place2_header(tag, sos)?;
    if tag.place_flag_has_clip_actions
        && let Some(actions) = &tag.clip_actions
    {
        sos.write_clip_actions(actions)?;
    }
    Ok(())
}

/// PlaceObject2Tag.getDataNoScript (:266).
pub fn write_place_object2_no_script(
    tag: &PlaceObject2Tag,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    write_place2_header_no_script(tag, sos)
}

fn write_place2_header(tag: &PlaceObject2Tag, sos: &mut SwfOutputStream) -> SwfOutputResult<()> {
    sos.write_ub(1, i32::from(tag.place_flag_has_clip_actions).into())?;
    write_place2_flags_tail(tag, sos)
}

fn write_place2_header_no_script(
    tag: &PlaceObject2Tag,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    sos.write_ub(1, 0)?;
    write_place2_flags_tail(tag, sos)
}

fn write_place2_flags_tail(
    tag: &PlaceObject2Tag,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    sos.write_ub(1, i32::from(tag.place_flag_has_clip_depth).into())?;
    sos.write_ub(1, i32::from(tag.place_flag_has_name).into())?;
    sos.write_ub(1, i32::from(tag.place_flag_has_ratio).into())?;
    sos.write_ub(1, i32::from(tag.place_flag_has_color_transform).into())?;
    sos.write_ub(1, i32::from(tag.place_flag_has_matrix).into())?;
    sos.write_ub(1, i32::from(tag.place_flag_has_character).into())?;
    sos.write_ub(1, i32::from(tag.place_flag_move).into())?;
    sos.write_ui16(tag.depth)?;
    if tag.place_flag_has_character {
        sos.write_ui16(tag.character_id)?;
    }
    if tag.place_flag_has_matrix {
        let matrix = tag.matrix.clone().unwrap_or_default();
        sos.write_matrix(&matrix)?;
    }
    if tag.place_flag_has_color_transform
        && let Some(cxform) = &tag.color_transform
    {
        sos.write_cxform_with_alpha(cxform)?;
    }
    if tag.place_flag_has_ratio {
        sos.write_ui16(tag.ratio)?;
    }
    if tag.place_flag_has_name {
        let name = tag.name.clone().unwrap_or_default();
        sos.write_string(&name)?;
    }
    if tag.place_flag_has_clip_depth {
        sos.write_ui16(tag.clip_depth)?;
    }
    Ok(())
}

fn write_place34_flags(
    has_clip_actions: bool,
    tag: &PlaceObject3Tag,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    sos.write_ub(1, i32::from(has_clip_actions).into())?;
    sos.write_ub(1, i32::from(tag.place_flag_has_clip_depth).into())?;
    sos.write_ub(1, i32::from(tag.place_flag_has_name).into())?;
    sos.write_ub(1, i32::from(tag.place_flag_has_ratio).into())?;
    sos.write_ub(1, i32::from(tag.place_flag_has_color_transform).into())?;
    sos.write_ub(1, i32::from(tag.place_flag_has_matrix).into())?;
    sos.write_ub(1, i32::from(tag.place_flag_has_character).into())?;
    sos.write_ub(1, i32::from(tag.place_flag_move).into())?;
    sos.write_ub(1, i32::from(tag.reserved).into())?;
    sos.write_ub(1, i32::from(tag.place_flag_opaque_background).into())?;
    sos.write_ub(1, i32::from(tag.place_flag_has_visible).into())?;
    sos.write_ub(1, i32::from(tag.place_flag_has_image).into())?;
    sos.write_ub(1, i32::from(tag.place_flag_has_class_name).into())?;
    sos.write_ub(1, i32::from(tag.place_flag_has_cache_as_bitmap).into())?;
    sos.write_ub(1, i32::from(tag.place_flag_has_blend_mode).into())?;
    sos.write_ub(1, i32::from(tag.place_flag_has_filter_list).into())?;
    sos.write_ui16(tag.depth)?;
    if tag.place_flag_has_class_name {
        let class_name = tag.class_name.clone().unwrap_or_default();
        sos.write_string(&class_name)?;
    } else if tag.place_flag_has_character {
        sos.write_ui16(tag.character_id)?;
    }
    if tag.place_flag_has_matrix {
        let matrix = tag.matrix.clone().unwrap_or_default();
        sos.write_matrix(&matrix)?;
    }
    if tag.place_flag_has_color_transform
        && let Some(cxform) = &tag.color_transform
    {
        sos.write_cxform_with_alpha(cxform)?;
    }
    if tag.place_flag_has_ratio {
        sos.write_ui16(tag.ratio)?;
    }
    if tag.place_flag_has_name {
        let name = tag.name.clone().unwrap_or_default();
        sos.write_string(&name)?;
    }
    if tag.place_flag_has_clip_depth {
        sos.write_ui16(tag.clip_depth)?;
    }
    if tag.place_flag_has_filter_list {
        let empty: &[Option<crate::flash::types::filters::filter::Filter>] = &[];
        let list = tag.surface_filter_list.as_deref().unwrap_or(empty);
        sos.write_filter_list(list)?;
    }
    if tag.place_flag_has_blend_mode {
        sos.write_ui8(tag.blend_mode)?;
    }
    if tag.place_flag_has_cache_as_bitmap && !tag.bitmap_cache_bug {
        sos.write_ui8(tag.bitmap_cache)?;
    }
    if tag.place_flag_has_visible {
        sos.write_ui8(tag.visible)?;
    }
    if tag.place_flag_opaque_background {
        let color = tag.background_color.unwrap_or_default();
        sos.write_rgba(&color)?;
    }
    Ok(())
}

/// PlaceObject3Tag.getData (:385).
pub fn write_place_object3(
    tag: &PlaceObject3Tag,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    write_place34_flags(tag.place_flag_has_clip_actions, tag, sos)?;
    if tag.place_flag_has_clip_actions
        && let Some(actions) = &tag.clip_actions
    {
        sos.write_clip_actions(actions)?;
    }
    Ok(())
}

/// PlaceObject3Tag.getDataNoScript (:447).
pub fn write_place_object3_no_script(
    tag: &PlaceObject3Tag,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    write_place34_flags(false, tag, sos)
}

/// Field-for-field view of PlaceObject4 as
/// PlaceObject3 (identical wire layout in Java;
/// PlaceObject4Tag extends PlaceObject3Tag).
trait FromPlace4 {
    fn from_place4(tag: &PlaceObject4Tag) -> Self;
}

impl FromPlace4 for PlaceObject3Tag {
    fn from_place4(tag: &PlaceObject4Tag) -> Self {
        Self {
            tag: tag.tag.clone(),
            place_flag_has_clip_actions: tag.place_flag_has_clip_actions,
            place_flag_has_clip_depth: tag.place_flag_has_clip_depth,
            place_flag_has_name: tag.place_flag_has_name,
            place_flag_has_ratio: tag.place_flag_has_ratio,
            place_flag_has_color_transform: tag.place_flag_has_color_transform,
            place_flag_has_matrix: tag.place_flag_has_matrix,
            place_flag_has_character: tag.place_flag_has_character,
            place_flag_move: tag.place_flag_move,
            reserved: tag.reserved,
            place_flag_opaque_background: tag.place_flag_opaque_background,
            place_flag_has_visible: tag.place_flag_has_visible,
            place_flag_has_image: tag.place_flag_has_image,
            place_flag_has_class_name: tag.place_flag_has_class_name,
            place_flag_has_cache_as_bitmap: tag.place_flag_has_cache_as_bitmap,
            place_flag_has_blend_mode: tag.place_flag_has_blend_mode,
            place_flag_has_filter_list: tag.place_flag_has_filter_list,
            depth: tag.depth,
            class_name: tag.class_name.clone(),
            character_id: tag.character_id,
            matrix: tag.matrix.clone(),
            color_transform: tag.color_transform.clone(),
            ratio: tag.ratio,
            name: tag.name.clone(),
            clip_depth: tag.clip_depth,
            surface_filter_list: tag.surface_filter_list.clone(),
            blend_mode: tag.blend_mode,
            bitmap_cache: tag.bitmap_cache,
            bitmap_cache_bug: tag.bitmap_cache_bug,
            visible: tag.visible,
            background_color: tag.background_color,
            clip_actions: tag.clip_actions.clone(),
        }
    }
}

/// PlaceObject4Tag.getData (:399).
pub fn write_place_object4(
    tag: &PlaceObject4Tag,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    let as3 = PlaceObject3Tag::from_place4(tag);
    write_place34_flags(tag.place_flag_has_clip_actions, &as3, sos)?;
    if tag.place_flag_has_clip_actions
        && let Some(actions) = &tag.clip_actions
    {
        sos.write_clip_actions(actions)?;
    }
    // Java getData tail (PlaceObject4Tag.java:458-464):
    // a missing serializer surfaces as the Java
    // IOException message, not the AMF error text.
    if let Some(amf_data) = &tag.amf_data {
        sos.write_amf3_object(amf_data).map_err(|error| {
            if let Some(nse) = error.as_no_serializer() {
                SwfOutputException::Message(format!(
                    "Class \"{}\" implements IExternalizable, it cannot be saved",
                    nse.get_class_name()
                ))
            } else {
                SwfOutputException::Message(error.to_string())
            }
        })?;
    }
    Ok(())
}

/// PlaceObject4Tag.getDataNoScript (:468).
pub fn write_place_object4_no_script(
    tag: &PlaceObject4Tag,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    let clone = PlaceObject3Tag::from_place4(tag);
    write_place34_flags(false, &clone, sos)
}

/// PlaceImagePrivateTag.getData (:68).
pub fn write_place_image_private(
    tag: &PlaceImagePrivateTag,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    sos.write_ui16(tag.image_id)?;
    sos.write_ui16(tag.depth)?;
    sos.write_rect(&tag.bounds)
}
