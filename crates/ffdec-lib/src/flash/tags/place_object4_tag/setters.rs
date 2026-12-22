// SPDX-License-Identifier: LGPL-3.0-or-later
//! Layout split of `PlaceObject4Tag`: needed-
//! characters/name-properties helpers and the
//! Java setter family (second inherent impl).

use std::collections::{HashMap, HashSet};

use crate::flash::types::clip_actions::ClipActions;
use crate::flash::types::color_transform::ColorTransform;
use crate::flash::types::cxform_with_alpha::CxformWithAlpha;
use crate::flash::types::filters::filter::Filter;
use crate::flash::types::rgba::Rgba;

use crate::flash::amf::amf3::amf3_value::Amf3Value;

use super::PlaceObject4Tag;
use crate::flash::types::has_character_id::HasCharacterId;
use crate::flash::types::matrix::Matrix;

use super::super::base::character_id_tag::CharacterIdTag;
use super::super::base::depth_tag::DepthTag;
use super::super::base::place_object_type_tag::PlaceObjectTypeTag;
use crate::flash::abc::avm2::instructions::asm_render::escape_pcode_string;

impl PlaceObject4Tag {
    /// Needed characters/classes (Java
    /// `getNeededCharacters`; class-name resolution
    /// via the SWF container is deferred — class
    /// names are reported into `needed_classes`).
    pub fn get_needed_characters<S: std::hash::BuildHasher>(
        &self,
        needed: &mut HashSet<i32, S>,
        needed_classes: &mut HashSet<String, S>,
    ) {
        if self.place_flag_has_character {
            needed.insert(self.character_id);
        }
        if self.place_flag_has_class_name
            && let Some(class_name) = &self.class_name
        {
            needed_classes.insert(class_name.clone());
        }
    }

    /// Name properties (Java `getNameProperties`:
    /// base + quoted `nm` when a name is placed).
    #[must_use]
    pub fn get_name_properties(&self) -> HashMap<String, String> {
        let mut ret = self.tag.get_name_properties();
        if self.place_flag_has_name {
            let name = self.name.clone().unwrap_or_default();
            ret.insert(
                "nm".to_string(),
                format!("\"{}\"", escape_pcode_string(&name)),
            );
        }
        ret
    }

    /// Background color (Java `getBackgroundColor`).
    #[must_use]
    pub const fn get_background_color(&self) -> Option<&Rgba> {
        if self.place_flag_opaque_background {
            self.background_color.as_ref()
        } else {
            None
        }
    }

    /// Sets the visible value + flag (Java
    /// `setVisible`).
    pub fn set_visible(&mut self, value: i32) {
        self.visible = value;
        self.place_flag_has_visible = true;
    }

    /// Sets the has-visible flag (Java
    /// `setPlaceFlagHasVisible`).
    pub fn set_place_flag_has_visible(&mut self, value: bool) {
        self.place_flag_has_visible = value;
    }

    /// Sets blend mode + flag (Java `setBlendMode`).
    pub fn set_blend_mode(&mut self, value: i32) {
        self.blend_mode = value;
        self.place_flag_has_blend_mode = true;
    }

    /// Sets the has-blend-mode flag (Java
    /// `setPlaceFlagHasBlendMode`).
    pub fn set_place_flag_has_blend_mode(&mut self, value: bool) {
        self.place_flag_has_blend_mode = value;
    }

    /// Sets bitmap cache + flag (Java
    /// `setBitmapCache`).
    pub fn set_bitmap_cache(&mut self, value: i32) {
        self.bitmap_cache = value;
        self.place_flag_has_cache_as_bitmap = true;
    }

    /// Sets the has-cache-as-bitmap flag (Java
    /// `setPlaceFlagHasCacheAsBitmap`).
    pub fn set_place_flag_has_cache_as_bitmap(&mut self, value: bool) {
        self.place_flag_has_cache_as_bitmap = value;
    }

    /// Sets background color + flag (Java
    /// `setBackgroundColor`).
    pub fn set_background_color(&mut self, value: Option<Rgba>) {
        self.place_flag_opaque_background = value.is_some();
        self.background_color = value;
    }

    /// Sets the opaque-background flag (Java
    /// `setPlaceFlagOpaqueBackground`).
    pub fn set_place_flag_opaque_background(&mut self, value: bool) {
        self.place_flag_opaque_background = value;
    }

    /// Sets filters (copied) + flag (Java
    /// `setFilters`).
    pub fn set_filters(&mut self, filters: Vec<Option<Filter>>) {
        self.surface_filter_list = Some(filters);
        self.place_flag_has_filter_list = true;
    }

    /// Sets the has-filter-list flag (Java
    /// `setPlaceFlagHasFilterList`).
    pub fn set_place_flag_has_filter_list(&mut self, value: bool) {
        self.place_flag_has_filter_list = value;
    }

    /// Sets ratio + flag (Java `setRatio`).
    pub fn set_ratio(&mut self, ratio: i32) {
        self.ratio = ratio;
        self.place_flag_has_ratio = true;
    }

    /// Sets the has-ratio flag (Java
    /// `setPlaceFlagHasRatio`).
    pub fn set_place_flag_has_ratio(&mut self, value: bool) {
        self.place_flag_has_ratio = value;
    }

    /// Sets clip actions (Java `setClipActions`).
    pub fn set_clip_actions(&mut self, clip_actions: Option<ClipActions>) {
        self.clip_actions = clip_actions;
    }

    /// Sets the has-clip-actions flag (Java
    /// `setPlaceFlagHasClipActions`).
    pub fn set_place_flag_has_clip_actions(&mut self, value: bool) {
        self.place_flag_has_clip_actions = value;
    }

    /// Sets the has-matrix flag (Java
    /// `setPlaceFlagHasMatrix`).
    pub fn set_place_flag_has_matrix(&mut self, value: bool) {
        self.place_flag_has_matrix = value;
    }

    /// Sets the move flag (Java `setPlaceFlagMove`).
    pub fn set_place_flag_move(&mut self, value: bool) {
        self.place_flag_move = value;
    }

    /// Sets the color transform via the alpha
    /// wrapper + flag (Java `setColorTransform`).
    pub fn set_color_transform(&mut self, color_transform: &ColorTransform) {
        self.color_transform = Some(CxformWithAlpha::from_color_transform(color_transform));
        self.place_flag_has_color_transform = true;
    }
}

impl PlaceObject4Tag {
    /// Trailing AMF3 data (Java `getAmfData`,
    /// PlaceObject4Tag.java:744).
    #[must_use]
    pub const fn get_amf_data(&self) -> &Option<Amf3Value> {
        &self.amf_data
    }
}

impl Default for PlaceObject4Tag {
    fn default() -> Self {
        Self::new()
    }
}

impl HasCharacterId for PlaceObject4Tag {
    fn get_character_id(&self) -> i32 {
        if self.place_flag_has_character && !self.place_flag_has_class_name {
            self.character_id
        } else {
            -1
        }
    }

    fn set_character_id(&mut self, character_id: i32) {
        if character_id >= 0 {
            self.place_flag_has_character = true;
            self.place_flag_has_class_name = false;
            self.character_id = character_id;
        } else {
            self.place_flag_has_character = false;
            self.character_id = -1;
        }
    }
}

impl CharacterIdTag for PlaceObject4Tag {}

impl DepthTag for PlaceObject4Tag {
    fn get_depth(&self) -> i32 {
        self.depth
    }

    fn set_depth(&mut self, depth: i32) {
        self.depth = depth;
    }
}

impl PlaceObjectTypeTag for PlaceObject4Tag {
    fn get_place_object_num(&self) -> i32 {
        4
    }

    fn get_matrix(&self) -> Option<&Matrix> {
        if self.place_flag_has_matrix {
            self.matrix.as_ref()
        } else {
            None
        }
    }

    fn set_matrix(&mut self, matrix: Matrix) {
        self.matrix = Some(matrix);
    }

    fn get_instance_name(&self) -> Option<&str> {
        if self.place_flag_has_name {
            self.name.as_deref()
        } else {
            None
        }
    }

    fn set_instance_name(&mut self, name: Option<String>) {
        self.place_flag_has_name = true;
        self.name = name;
    }

    fn get_class_name(&self) -> Option<&str> {
        if self.place_flag_has_class_name {
            self.class_name.as_deref()
        } else {
            None
        }
    }

    fn set_class_name(&mut self, class_name: Option<String>) {
        self.place_flag_has_class_name = true;
        self.class_name = class_name;
    }

    fn get_blend_mode(&self) -> i32 {
        self.blend_mode
    }

    fn get_clip_depth(&self) -> i32 {
        if self.place_flag_has_clip_depth {
            self.clip_depth
        } else {
            -1
        }
    }

    fn cache_as_bitmap(&self) -> bool {
        self.place_flag_has_cache_as_bitmap && self.bitmap_cache == 1
    }

    fn has_image(&self) -> bool {
        self.place_flag_has_image
    }

    fn get_bitmap_cache(&self) -> Option<i32> {
        if self.place_flag_has_cache_as_bitmap {
            Some(self.bitmap_cache)
        } else {
            None
        }
    }

    fn is_visible(&self) -> bool {
        if self.place_flag_has_visible {
            self.visible == 1
        } else {
            true
        }
    }

    fn get_visible(&self) -> Option<i32> {
        if self.place_flag_has_visible {
            Some(self.visible)
        } else {
            None
        }
    }

    fn flag_move(&self) -> bool {
        self.place_flag_move
    }

    fn get_ratio(&self) -> i32 {
        if self.place_flag_has_ratio {
            self.ratio
        } else {
            -1
        }
    }

    fn get_filters(&self) -> Option<&Vec<Option<Filter>>> {
        if self.place_flag_has_filter_list {
            self.surface_filter_list.as_ref()
        } else {
            None
        }
    }

    /// Java `getClipActions` (PlaceObject4Tag.java:721-727).
    fn get_clip_actions(&self) -> Option<&ClipActions> {
        if self.place_flag_has_clip_actions {
            self.clip_actions.as_ref()
        } else {
            None
        }
    }

    /// Java `setClipActions` (PlaceObject4Tag.java:765-767).
    fn set_clip_actions(&mut self, clip_actions: Option<ClipActions>) {
        self.clip_actions = clip_actions;
    }

    /// Java `setPlaceFlagHasClipActions`
    /// (PlaceObject4Tag.java:770-772).
    fn set_place_flag_has_clip_actions(&mut self, value: bool) {
        self.place_flag_has_clip_actions = value;
    }

    /// Java `getBackgroundColor`
    /// (PlaceObject4Tag.java:678-683).
    fn get_background_color(&self) -> Option<&Rgba> {
        if self.place_flag_opaque_background {
            self.background_color.as_ref()
        } else {
            None
        }
    }

    /// Java `getAmfData` (PlaceObject4Tag.java:744-746).
    fn get_amf_data(&self) -> Option<&Amf3Value> {
        self.amf_data.as_ref()
    }
}
