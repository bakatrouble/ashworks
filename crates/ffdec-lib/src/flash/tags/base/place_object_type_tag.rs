// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.tags.base.PlaceObjectTypeTag`.
//! The typed abstract accessors landed FLEX-218
//! tags2 slice 6 (clip actions get/set + flag,
//! background color, AMF data) as trait defaults
//! matching the PlaceObject (v1) null/no-op
//! impls, overridden per variant. Documented
//! omission: `getColorTransform` — Java returns
//! the `CXFORM`/`CXFORMWITHALPHA` subclass whose
//! getters override the base constants; the port
//! stores cxform terms directly on the tags, so
//! a base-typed return would be lossy (read the
//! tag's `color_transform` field instead).

use crate::flash::amf::amf3::amf3_value::Amf3Value;
use crate::flash::types::clip_actions::ClipActions;
use crate::flash::types::filters::filter::Filter;
use crate::flash::types::matrix::Matrix;
use crate::flash::types::rgba::Rgba;

use super::character_id_tag::CharacterIdTag;
use super::depth_tag::DepthTag;

/// PlaceObject-family tag (Java abstract
/// `PlaceObjectTypeTag`).
pub trait PlaceObjectTypeTag: CharacterIdTag + DepthTag {
    /// PlaceObject variant number (Java
    /// `getPlaceObjectNum`).
    fn get_place_object_num(&self) -> i32;

    /// Transform matrix (Java `getMatrix`; Java
    /// `null` when the variant has no matrix ports
    /// as `None`).
    fn get_matrix(&self) -> Option<&Matrix>;

    /// Sets the transform matrix (Java
    /// `setMatrix`).
    fn set_matrix(&mut self, matrix: Matrix);

    /// Instance name (Java `getInstanceName`;
    /// Java `null` ports as `None`).
    fn get_instance_name(&self) -> Option<&str>;

    /// Sets the instance name (Java
    /// `setInstanceName`).
    fn set_instance_name(&mut self, name: Option<String>);

    /// Class name (Java `getClassName`).
    fn get_class_name(&self) -> Option<&str>;

    /// Sets the class name (Java `setClassName`).
    fn set_class_name(&mut self, class_name: Option<String>);

    /// Blend mode (Java `getBlendMode`).
    fn get_blend_mode(&self) -> i32;

    /// Clip depth (Java `getClipDepth`; -1 when
    /// the tag has no clip depth).
    fn get_clip_depth(&self) -> i32;

    /// Cache-as-bitmap flag (Java
    /// `cacheAsBitmap`).
    fn cache_as_bitmap(&self) -> bool;

    /// Whether the placed character has an image
    /// (Java `hasImage`).
    fn has_image(&self) -> bool;

    /// Bitmap cache mode (Java `getBitmapCache`).
    fn get_bitmap_cache(&self) -> Option<i32>;

    /// Visibility (Java `isVisible`).
    fn is_visible(&self) -> bool;

    /// Visibility flag (Java `getVisible`).
    fn get_visible(&self) -> Option<i32>;

    /// Move flag (Java `flagMove`).
    fn flag_move(&self) -> bool;

    /// Ratio (Java `getRatio`; -1 when unset).
    fn get_ratio(&self) -> i32;

    /// Surface filters (Java `getFilters`; Java
    /// `null` entries preserved as `None`).
    fn get_filters(&self) -> Option<&Vec<Option<Filter>>>;

    /// Clip actions (Java `getClipActions`,
    /// PlaceObjectTypeTag.java:174; default `None`
    /// matches PlaceObjectTag's `return null`).
    fn get_clip_actions(&self) -> Option<&ClipActions> {
        None
    }

    /// Sets clip actions (Java `setClipActions`;
    /// default no-op matches PlaceObjectTag's
    /// empty setter).
    fn set_clip_actions(&mut self, _clip_actions: Option<ClipActions>) {}

    /// Sets the has-clip-actions flag (Java
    /// `setPlaceFlagHasClipActions`; default
    /// no-op matches PlaceObjectTag).
    fn set_place_flag_has_clip_actions(&mut self, _value: bool) {}

    /// Background color (Java
    /// `getBackgroundColor`; default `None`
    /// matches the v1/v2 `return null` impls).
    fn get_background_color(&self) -> Option<&Rgba> {
        None
    }

    /// AMF clip data (Java `getAmfData`; default
    /// `None` matches the v1-v3 `return null`
    /// impls, PlaceObject4 overrides).
    fn get_amf_data(&self) -> Option<&Amf3Value> {
        None
    }
}
