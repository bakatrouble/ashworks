// SPDX-License-Identifier: LGPL-3.0-or-later
//! Layout split of `PlaceObject2Tag`: the
//! `PlaceObjectTypeTag` trait impl (Java
//! abstract accessors, PlaceObject2Tag.java
//! overrides; clip-action accessors landed
//! FLEX-218 tags2 slice 6).

use crate::flash::tags::place_object2_tag::PlaceObject2Tag;
use crate::flash::types::clip_actions::ClipActions;
use crate::flash::types::matrix::Matrix;

use super::base::place_object_type_tag::PlaceObjectTypeTag;

impl PlaceObjectTypeTag for PlaceObject2Tag {
    fn get_place_object_num(&self) -> i32 {
        2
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
        None
    }

    fn set_class_name(&mut self, _class_name: Option<String>) {
        // Java: not supported for this variant.
    }

    fn get_blend_mode(&self) -> i32 {
        0
    }

    fn get_clip_depth(&self) -> i32 {
        if self.place_flag_has_clip_depth {
            self.clip_depth
        } else {
            -1
        }
    }

    fn cache_as_bitmap(&self) -> bool {
        false
    }

    fn has_image(&self) -> bool {
        false
    }

    fn get_bitmap_cache(&self) -> Option<i32> {
        None
    }

    fn is_visible(&self) -> bool {
        true
    }

    fn get_visible(&self) -> Option<i32> {
        None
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

    fn get_filters(&self) -> Option<&Vec<Option<crate::flash::types::filters::filter::Filter>>> {
        None
    }

    /// Java `getClipActions` (PlaceObject2Tag.java:468-474).
    fn get_clip_actions(&self) -> Option<&ClipActions> {
        if self.place_flag_has_clip_actions {
            self.clip_actions.as_ref()
        } else {
            None
        }
    }

    /// Java `setClipActions` (PlaceObject2Tag.java:506-508).
    fn set_clip_actions(&mut self, clip_actions: Option<ClipActions>) {
        self.clip_actions = clip_actions;
    }

    /// Java `setPlaceFlagHasClipActions`
    /// (PlaceObject2Tag.java:511-513).
    fn set_place_flag_has_clip_actions(&mut self, value: bool) {
        self.place_flag_has_clip_actions = value;
    }
}
