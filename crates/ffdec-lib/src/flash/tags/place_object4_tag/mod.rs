// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.tags.PlaceObject4Tag`
//! (= PlaceObject3 layout + trailing AMF3 data;
//! the `amf_data` field is the text-held
//! `Amf3Value`, read via
//! `SwfInputStream::read_amf3_object`).
//! Documented deferrals:
//! `ASMSourceContainer` script export, class-name
//! needed-characters resolution (needs the SWF
//! container; class names go to `needed_classes`),
//! and CLIPACTIONS record parsing (records raw).

use crate::flash::amf::amf3::amf3_input_stream::Amf3ReadError;
use crate::flash::amf::amf3::amf3_value::Amf3Value;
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

/// PlaceObject4 tag (Java `PlaceObject4Tag`).
#[expect(
    clippy::struct_excessive_bools,
    reason = "PlaceObject4 flags byte bits including hasImage/hasAlpha are independent spec fields mirroring the wire layout"
)]
#[derive(Debug, Clone)]
pub struct PlaceObject4Tag {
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
    /// Trailing AMF3 data (Java `amfData`,
    /// PlaceObject4Tag.java:259; the text-held
    /// `Amf3Value` wrapper).
    pub amf_data: Option<Amf3Value>,
}

/// Conditional fields read by `PlaceObject4Tag::read_place_fields`.
struct PlaceFields {
    depth: i32,
    class_name: Option<String>,
    character_id: i32,
    matrix: Option<Matrix>,
    color_transform: Option<CxformWithAlpha>,
    ratio: i32,
    name: Option<String>,
    clip_depth: i32,
    surface_filter_list: Option<Vec<Option<Filter>>>,
    blend_mode: i32,
    bitmap_cache: i32,
    bitmap_cache_bug: bool,
    visible: i32,
    background_color: Option<Rgba>,
    clip_actions: Option<ClipActions>,
}

impl PlaceObject4Tag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 94;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "PlaceObject4";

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
            amf_data: None,
        }
    }

    /// From parsed bytes (Java `(sis, data)`
    /// constructor; 16 flag bits then conditional
    /// fields in upstream order).
    pub fn from_data(
        sis: &mut SwfInputStream<'_>,
        data: ByteArrayRange,
    ) -> Result<Self, EndOfStreamException> {
        let flags = Self::read_place_flags(sis)?;
        let fields = Self::read_place_fields(sis, &data, flags)?;
        let amf_data = Self::read_trailing_amf_object(sis)?;
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            place_flag_has_clip_actions: Self::place_flag(flags, 0),
            place_flag_has_clip_depth: Self::place_flag(flags, 1),
            place_flag_has_name: Self::place_flag(flags, 2),
            place_flag_has_ratio: Self::place_flag(flags, 3),
            place_flag_has_color_transform: Self::place_flag(flags, 4),
            place_flag_has_matrix: Self::place_flag(flags, 5),
            place_flag_has_character: Self::place_flag(flags, 6),
            place_flag_move: Self::place_flag(flags, 7),
            reserved: Self::place_flag(flags, 8),
            place_flag_opaque_background: Self::place_flag(flags, 9),
            place_flag_has_visible: Self::place_flag(flags, 10),
            place_flag_has_image: Self::place_flag(flags, 11),
            place_flag_has_class_name: Self::place_flag(flags, 12),
            place_flag_has_cache_as_bitmap: Self::place_flag(flags, 13),
            place_flag_has_blend_mode: Self::place_flag(flags, 14),
            place_flag_has_filter_list: Self::place_flag(flags, 15),
            depth: fields.depth,
            class_name: fields.class_name,
            character_id: fields.character_id,
            matrix: fields.matrix,
            color_transform: fields.color_transform,
            ratio: fields.ratio,
            name: fields.name,
            clip_depth: fields.clip_depth,
            surface_filter_list: fields.surface_filter_list,
            blend_mode: fields.blend_mode,
            bitmap_cache: fields.bitmap_cache,
            bitmap_cache_bug: fields.bitmap_cache_bug,
            visible: fields.visible,
            background_color: fields.background_color,
            clip_actions: fields.clip_actions,
            amf_data,
        })
    }

    /// Reads the 16 place flag bits in upstream order.
    fn read_place_flags(sis: &mut SwfInputStream<'_>) -> Result<u32, EndOfStreamException> {
        let mut flags: u32 = 0;
        for bit_index in 0..16 {
            if sis.read_ub(1)? == 1 {
                flags |= 1 << bit_index;
            }
        }
        Ok(flags)
    }

    /// Whether flag bit `index` is set.
    fn place_flag(flags: u32, index: u32) -> bool {
        flags & (1 << index) != 0
    }

    /// Conditional fields of `from_data` in upstream order.
    fn read_place_fields(
        sis: &mut SwfInputStream<'_>,
        data: &ByteArrayRange,
        flags: u32,
    ) -> Result<PlaceFields, EndOfStreamException> {
        let place_flag_has_clip_actions = Self::place_flag(flags, 0);
        let place_flag_has_clip_depth = Self::place_flag(flags, 1);
        let place_flag_has_name = Self::place_flag(flags, 2);
        let place_flag_has_ratio = Self::place_flag(flags, 3);
        let place_flag_has_color_transform = Self::place_flag(flags, 4);
        let place_flag_has_matrix = Self::place_flag(flags, 5);
        let place_flag_has_character = Self::place_flag(flags, 6);
        let place_flag_opaque_background = Self::place_flag(flags, 9);
        let place_flag_has_visible = Self::place_flag(flags, 10);
        let place_flag_has_class_name = Self::place_flag(flags, 12);
        let place_flag_has_cache_as_bitmap = Self::place_flag(flags, 13);
        let place_flag_has_blend_mode = Self::place_flag(flags, 14);
        let place_flag_has_filter_list = Self::place_flag(flags, 15);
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
            Some(PlaceObject2Tag::read_clip_actions(sis, data)?)
        } else {
            None
        };
        Ok(PlaceFields {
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

    /// Trailing AMF3 object of `from_data`.
    fn read_trailing_amf_object(
        sis: &mut SwfInputStream<'_>,
    ) -> Result<Option<Amf3Value>, EndOfStreamException> {
        Ok(if sis.available() > 0 {
            match sis.read_amf3_object() {
                Ok(value) => Some(value),
                Err(error) => {
                    let incomplete = error
                        .as_no_serializer()
                        .map(|nse| nse.get_incomplete_data().clone());
                    match (incomplete, error) {
                        (Some(Some(enum_value)), _) => {
                            Some(Amf3Value::with_value(Some(&enum_value)).unwrap_or_default())
                        }
                        (Some(None), _) => Some(Amf3Value::new()),
                        (_, Amf3ReadError::EndOfStream(eos)) => return Err(eos),
                        (_, other) => {
                            return Err(EndOfStreamException {
                                message: other.to_string(),
                            });
                        }
                    }
                }
            }
        } else {
            None
        })
    }
}
