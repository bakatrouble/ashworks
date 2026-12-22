// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.tags.PlaceObject3Tag`.
//! Documented deferrals: serialization,
//! `ASMSourceContainer` script export, class-name
//! needed-characters resolution (needs the SWF
//! container; class names go to `needed_classes`),
//! and CLIPACTIONS record parsing (records raw).

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;
use crate::flash::types::clip_actions::ClipActions;
use crate::flash::types::cxform_with_alpha::CxformWithAlpha;
use crate::flash::types::filters::filter::Filter;
use crate::flash::types::matrix::Matrix;
use crate::flash::types::rgba::Rgba;

use super::place_object2_tag::PlaceObject2Tag;
use super::tag::Tag;

pub mod setters;

/// PlaceObject3 tag (Java `PlaceObject3Tag`).
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent flags, each accessed separately; packing into bits would only add accessors"
)]
#[derive(Debug, Clone)]
pub struct PlaceObject3Tag {
    /// Base tag state (Java superclass).
    pub tag: Tag,
    /// Has clip actions flag (Java
    /// `placeFlagHasClipActions`).
    pub place_flag_has_clip_actions: bool,
    /// Has clip depth flag (Java
    /// `placeFlagHasClipDepth`).
    pub place_flag_has_clip_depth: bool,
    /// Has name flag (Java `placeFlagHasName`).
    pub place_flag_has_name: bool,
    /// Has ratio flag (Java `placeFlagHasRatio`).
    pub place_flag_has_ratio: bool,
    /// Has color transform flag (Java
    /// `placeFlagHasColorTransform`).
    pub place_flag_has_color_transform: bool,
    /// Has matrix flag (Java `placeFlagHasMatrix`).
    pub place_flag_has_matrix: bool,
    /// Has character flag (Java
    /// `placeFlagHasCharacter`).
    pub place_flag_has_character: bool,
    /// Move flag (Java `placeFlagMove`).
    pub place_flag_move: bool,
    /// Reserved flag bit (Java `reserved`).
    pub reserved: bool,
    /// Opaque background flag (Java
    /// `placeFlagOpaqueBackground`).
    pub place_flag_opaque_background: bool,
    /// Has visible flag (Java `placeFlagHasVisible`).
    pub place_flag_has_visible: bool,
    /// Has image flag (Java `placeFlagHasImage`).
    pub place_flag_has_image: bool,
    /// Has class name flag (Java
    /// `placeFlagHasClassName`).
    pub place_flag_has_class_name: bool,
    /// Has cache-as-bitmap flag (Java
    /// `placeFlagHasCacheAsBitmap`).
    pub place_flag_has_cache_as_bitmap: bool,
    /// Has blend mode flag (Java
    /// `placeFlagHasBlendMode`).
    pub place_flag_has_blend_mode: bool,
    /// Has filter list flag (Java
    /// `placeFlagHasFilterList`).
    pub place_flag_has_filter_list: bool,
    /// Depth (Java `depth`).
    pub depth: i32,
    /// Class name (Java `className`).
    pub class_name: Option<String>,
    /// Character id (Java `characterId`).
    pub character_id: i32,
    /// Transform matrix (Java `matrix`).
    pub matrix: Option<Matrix>,
    /// Color transform (Java `colorTransform`).
    pub color_transform: Option<CxformWithAlpha>,
    /// Ratio (Java `ratio`).
    pub ratio: i32,
    /// Instance name (Java `name`).
    pub name: Option<String>,
    /// Clip depth (Java `clipDepth`).
    pub clip_depth: i32,
    /// Surface filters (Java `surfaceFilterList`).
    pub surface_filter_list: Option<Vec<Option<Filter>>>,
    /// Blend mode (Java `blendMode`).
    pub blend_mode: i32,
    /// Bitmap cache (Java `bitmapCache`).
    pub bitmap_cache: i32,
    /// Bitmap-cache EOF quirk flag (Java internal
    /// `bitmapCacheBug`).
    pub bitmap_cache_bug: bool,
    /// Visible flag value (Java `visible`).
    pub visible: i32,
    /// Background color (Java `backgroundColor`).
    pub background_color: Option<Rgba>,
    /// Clip actions (Java `clipActions`; records
    /// raw — deferred).
    pub clip_actions: Option<ClipActions>,
}

/// Arguments for [`new_with_parts`].
pub struct NewWithPartsArgs {
    pub place_flag_move: bool,
    pub depth: i32,
    pub class_name: Option<String>,
    pub character_id: i32,
    pub matrix: Option<Matrix>,
    pub color_transform: Option<CxformWithAlpha>,
    pub ratio: i32,
    pub name: Option<String>,
    pub clip_depth: i32,
    pub surface_filter_list: Option<Vec<Option<Filter>>>,
    pub blend_mode: i32,
    pub bitmap_cache: Option<i32>,
    pub visible: i32,
    pub background_color: Option<Rgba>,
    pub clip_actions: Option<ClipActions>,
    pub place_flag_has_image: bool,
}

impl PlaceObject3Tag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 70;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "PlaceObject3";

    /// Fresh tag (Java `(SWF)` constructor: all
    /// flags false, fields zero/null).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            place_flag_has_clip_actions: false,
            place_flag_has_clip_depth: false,
            place_flag_has_name: false,
            place_flag_has_ratio: false,
            place_flag_has_color_transform: false,
            place_flag_has_matrix: false,
            place_flag_has_character: false,
            place_flag_move: false,
            reserved: false,
            place_flag_opaque_background: false,
            place_flag_has_visible: false,
            place_flag_has_image: false,
            place_flag_has_class_name: false,
            place_flag_has_cache_as_bitmap: false,
            place_flag_has_blend_mode: false,
            place_flag_has_filter_list: false,
            depth: 0,
            class_name: None,
            character_id: 0,
            matrix: None,
            color_transform: None,
            ratio: 0,
            name: None,
            clip_depth: 0,
            surface_filter_list: None,
            blend_mode: 0,
            bitmap_cache: 0,
            bitmap_cache_bug: false,
            visible: 0,
            background_color: None,
            clip_actions: None,
        }
    }

    /// Parts constructor (Java
    /// `PlaceObject3Tag(SWF, ...)` :265-303: flags
    /// derived from nullability/sign of the parts;
    /// the SWF back-ref is not modeled).
    #[must_use]
    pub fn new_with_parts(args: NewWithPartsArgs) -> Self {
        let NewWithPartsArgs {
            place_flag_move,
            depth,
            class_name,
            character_id,
            matrix,
            color_transform,
            ratio,
            name,
            clip_depth,
            surface_filter_list,
            blend_mode,
            bitmap_cache,
            visible,
            background_color,
            clip_actions,
            place_flag_has_image,
        } = args;
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            place_flag_has_clip_actions: clip_actions.is_some(),
            place_flag_has_clip_depth: clip_depth >= 0,
            place_flag_has_name: name.is_some(),
            place_flag_has_ratio: ratio >= 0,
            place_flag_has_color_transform: color_transform.is_some(),
            place_flag_has_matrix: matrix.is_some(),
            place_flag_has_character: character_id >= 0,
            place_flag_move,
            reserved: false,
            place_flag_opaque_background: background_color.is_some(),
            place_flag_has_visible: visible >= 0,
            place_flag_has_image,
            place_flag_has_class_name: class_name.is_some(),
            place_flag_has_cache_as_bitmap: bitmap_cache.is_some(),
            place_flag_has_blend_mode: blend_mode >= 0,
            place_flag_has_filter_list: surface_filter_list.is_some(),
            depth,
            class_name,
            character_id,
            matrix,
            color_transform,
            ratio,
            name,
            clip_depth,
            surface_filter_list,
            blend_mode,
            bitmap_cache: bitmap_cache.unwrap_or(0),
            bitmap_cache_bug: false,
            visible,
            background_color,
            clip_actions,
        }
    }

    /// From parsed bytes (Java `(sis, data)`
    /// constructor; 16 flag bits then conditional
    /// fields in upstream order).
    #[expect(
        clippy::too_many_lines,
        reason = "mirrors the upstream readData statement-for-statement"
    )]
    pub fn from_data(
        sis: &mut SwfInputStream<'_>,
        data: ByteArrayRange,
    ) -> Result<Self, EndOfStreamException> {
        let place_flag_has_clip_actions = sis.read_ub(1)? == 1;
        let place_flag_has_clip_depth = sis.read_ub(1)? == 1;
        let place_flag_has_name = sis.read_ub(1)? == 1;
        let place_flag_has_ratio = sis.read_ub(1)? == 1;
        let place_flag_has_color_transform = sis.read_ub(1)? == 1;
        let place_flag_has_matrix = sis.read_ub(1)? == 1;
        let place_flag_has_character = sis.read_ub(1)? == 1;
        let place_flag_move = sis.read_ub(1)? == 1;
        let reserved = sis.read_ub(1)? == 1;
        let place_flag_opaque_background = sis.read_ub(1)? == 1;
        let place_flag_has_visible = sis.read_ub(1)? == 1;
        let place_flag_has_image = sis.read_ub(1)? == 1;
        let place_flag_has_class_name = sis.read_ub(1)? == 1;
        let place_flag_has_cache_as_bitmap = sis.read_ub(1)? == 1;
        let place_flag_has_blend_mode = sis.read_ub(1)? == 1;
        let place_flag_has_filter_list = sis.read_ub(1)? == 1;
        let depth = sis.read_ui16()?;
        let (class_name, character_id) = if place_flag_has_class_name {
            (Some(sis.read_string()?), 0)
        } else if place_flag_has_character {
            (None, sis.read_ui16()?)
        } else {
            (None, 0)
        };
        let matrix = if place_flag_has_matrix {
            Some(sis.read_matrix()?)
        } else {
            None
        };
        let color_transform = if place_flag_has_color_transform {
            Some(sis.read_cxform_with_alpha()?)
        } else {
            None
        };
        let ratio = if place_flag_has_ratio {
            sis.read_ui16()?
        } else {
            0
        };
        let name = if place_flag_has_name {
            Some(sis.read_string()?)
        } else {
            None
        };
        let clip_depth = if place_flag_has_clip_depth {
            sis.read_ui16()?
        } else {
            0
        };
        let surface_filter_list = if place_flag_has_filter_list {
            Some(sis.read_filter_list()?)
        } else {
            None
        };
        let blend_mode = if place_flag_has_blend_mode {
            sis.read_ui8()?
        } else {
            0
        };
        let (bitmap_cache, bitmap_cache_bug) = if place_flag_has_cache_as_bitmap {
            // Java catches EndOfStreamException:
            // bug flag set, value 1.
            match sis.read_ui8() {
                Ok(v) => (v, false),
                Err(_) => (1, true),
            }
        } else {
            (0, false)
        };
        let visible = if place_flag_has_visible {
            sis.read_ui8()?
        } else {
            0
        };
        let background_color = if place_flag_opaque_background {
            Some(sis.read_rgba()?)
        } else {
            None
        };
        let clip_actions = if place_flag_has_clip_actions {
            Some(PlaceObject2Tag::read_clip_actions(sis, &data)?)
        } else {
            None
        };
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            place_flag_has_clip_actions,
            place_flag_has_clip_depth,
            place_flag_has_name,
            place_flag_has_ratio,
            place_flag_has_color_transform,
            place_flag_has_matrix,
            place_flag_has_character,
            place_flag_move,
            reserved,
            place_flag_opaque_background,
            place_flag_has_visible,
            place_flag_has_image,
            place_flag_has_class_name,
            place_flag_has_cache_as_bitmap,
            place_flag_has_blend_mode,
            place_flag_has_filter_list,
            depth,
            class_name,
            character_id,
            matrix,
            color_transform,
            ratio,
            name,
            clip_depth,
            surface_filter_list,
            blend_mode,
            bitmap_cache,
            bitmap_cache_bug,
            visible,
            background_color,
            clip_actions,
        })
    }
}
