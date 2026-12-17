// SPDX-License-Identifier: LGPL-3.0-or-later
//! Synthesized-placement field set for
//! `DepthState::to_place_object_tag` (split
//! from `depth_state` for the file-size cap;
//! Java PO3/PO4 parts-constructor argument
//! list, DepthState.java:282-286).

use crate::flash::types::clip_actions::ClipActions;
use crate::flash::types::filters::Filter;
use crate::flash::types::matrix::Matrix;
use crate::flash::types::rgba::Rgba;

use super::depth_state::DepthState;

/// Shared synthesized-placement field set for
/// the PO3/PO4 branches of `to_place_object_tag`
/// (Java constructor argument list, PO3/PO4
/// ctors): flags derive from presence/`>= 0`
/// tests exactly as upstream.
pub(super) struct SynthesizedPlace {
    pub(super) class_name: Option<String>,
    pub(super) character_id: i32,
    pub(super) matrix: Option<Matrix>,
    pub(super) color_transform: Option<crate::flash::types::cxform_with_alpha::CxformWithAlpha>,
    pub(super) ratio: i32,
    pub(super) name: Option<String>,
    pub(super) clip_depth: i32,
    pub(super) filters: Option<Vec<Option<Filter>>>,
    pub(super) blend_mode: i32,
    pub(super) bitmap_cache: i32,
    pub(super) visible: i32,
    pub(super) background_color: Option<Rgba>,
    pub(super) clip_actions: Option<ClipActions>,
    pub(super) has_image: bool,
}

impl SynthesizedPlace {
    pub(super) fn from_state(
        state: &DepthState,
        color_transform: Option<crate::flash::types::cxform_with_alpha::CxformWithAlpha>,
    ) -> Self {
        Self {
            class_name: state.class_name.clone(),
            character_id: state.character_id,
            matrix: state.matrix.clone(),
            color_transform,
            ratio: state.ratio,
            name: state.instance_name.clone(),
            clip_depth: state.clip_depth,
            filters: if state.filters.is_empty() {
                None
            } else {
                Some(state.filters.clone())
            },
            blend_mode: state.blend_mode,
            // Java passes autoboxed 0/1 integers:
            // the has-cache/has-visible flags are
            // therefore always present upstream.
            bitmap_cache: i32::from(state.cache_as_bitmap_flag),
            visible: i32::from(state.is_visible),
            background_color: state.back_ground_color,
            clip_actions: state.clip_actions.clone(),
            has_image: state.has_image,
        }
    }

    pub(super) fn into_place3(
        self,
        depth: i32,
    ) -> crate::flash::tags::place_object3_tag::PlaceObject3Tag {
        use crate::flash::tags::place_object3_tag::PlaceObject3Tag;

        let mut place = PlaceObject3Tag::new();
        place.depth = depth;
        place.place_flag_has_class_name = self.class_name.is_some();
        place.class_name = self.class_name;
        place.character_id = self.character_id;
        place.place_flag_has_character = self.character_id >= 0;
        place.place_flag_has_matrix = self.matrix.is_some();
        place.matrix = self.matrix;
        place.place_flag_has_color_transform = self.color_transform.is_some();
        place.color_transform = self.color_transform;
        place.ratio = self.ratio;
        place.place_flag_has_ratio = self.ratio >= 0;
        place.place_flag_has_name = self.name.is_some();
        place.name = self.name;
        place.clip_depth = self.clip_depth;
        place.place_flag_has_clip_depth = self.clip_depth >= 0;
        place.place_flag_has_filter_list = self.filters.is_some();
        place.surface_filter_list = self.filters;
        place.blend_mode = self.blend_mode;
        place.place_flag_has_blend_mode = self.blend_mode >= 0;
        place.bitmap_cache = self.bitmap_cache;
        place.place_flag_has_cache_as_bitmap = true;
        place.visible = self.visible;
        place.place_flag_has_visible = true;
        place.place_flag_opaque_background = self.background_color.is_some();
        place.background_color = self.background_color;
        place.place_flag_has_clip_actions = self.clip_actions.is_some();
        place.clip_actions = self.clip_actions;
        place.place_flag_has_image = self.has_image;
        place
    }

    pub(super) fn into_place4(
        self,
        depth: i32,
    ) -> crate::flash::tags::place_object4_tag::PlaceObject4Tag {
        use crate::flash::tags::place_object4_tag::PlaceObject4Tag;

        let mut place = PlaceObject4Tag::new();
        place.depth = depth;
        place.place_flag_has_class_name = self.class_name.is_some();
        place.class_name = self.class_name;
        place.character_id = self.character_id;
        place.place_flag_has_character = self.character_id >= 0;
        place.place_flag_has_matrix = self.matrix.is_some();
        place.matrix = self.matrix;
        place.place_flag_has_color_transform = self.color_transform.is_some();
        place.color_transform = self.color_transform;
        place.ratio = self.ratio;
        place.place_flag_has_ratio = self.ratio >= 0;
        place.place_flag_has_name = self.name.is_some();
        place.name = self.name;
        place.clip_depth = self.clip_depth;
        place.place_flag_has_clip_depth = self.clip_depth >= 0;
        place.place_flag_has_filter_list = self.filters.is_some();
        place.surface_filter_list = self.filters;
        place.blend_mode = self.blend_mode;
        place.place_flag_has_blend_mode = self.blend_mode >= 0;
        place.bitmap_cache = self.bitmap_cache;
        place.place_flag_has_cache_as_bitmap = true;
        place.visible = self.visible;
        place.place_flag_has_visible = true;
        place.place_flag_opaque_background = self.background_color.is_some();
        place.background_color = self.background_color;
        place.place_flag_has_clip_actions = self.clip_actions.is_some();
        place.clip_actions = self.clip_actions;
        place.place_flag_has_image = self.has_image;
        // Java passes null amfData here even
        // though the state carries bytes.
        place.amf_data = None;
        place
    }
}
