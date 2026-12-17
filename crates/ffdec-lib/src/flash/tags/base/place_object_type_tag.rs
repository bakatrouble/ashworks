// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.tags.base.PlaceObjectTypeTag`.
//! Documented deferrals: the abstract accessors
//! typed by unported types (`FILTER` list,
//! `CLIPACTIONS`, `RGBA` background color, AMF
//! clip data) and the unsupported-setter defaults
//! are omitted until those types land; the
//! storage contract (character id, depth, matrix,
//! names, blend/clip/visibility flags) is ported.

use crate::flash::types::filters::filter::Filter;
use crate::flash::types::matrix::Matrix;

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
}
