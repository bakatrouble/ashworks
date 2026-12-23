// SPDX-License-Identifier: LGPL-3.0-or-later
//! PlaceObject3 flag/tail read phases (split out of
//! `mod` for the 400-line layout limit).

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;
use crate::flash::types::clip_actions::ClipActions;
use crate::flash::types::filters::filter::Filter;
use crate::flash::types::rgba::Rgba;

use super::super::place_object2_tag::PlaceObject2Tag;

/// The 16 place-flag bits of `PlaceObject3Tag`, packed
/// in wire order (first read = most-significant bit).
pub(super) struct Place3Flags(u16);

impl Place3Flags {
    fn bit(&self, bit: u16) -> bool {
        self.0 & bit != 0
    }
    pub(super) fn place_flag_has_clip_actions(&self) -> bool {
        self.bit(1 << 15)
    }
    pub(super) fn place_flag_has_clip_depth(&self) -> bool {
        self.bit(1 << 14)
    }
    pub(super) fn place_flag_has_name(&self) -> bool {
        self.bit(1 << 13)
    }
    pub(super) fn place_flag_has_ratio(&self) -> bool {
        self.bit(1 << 12)
    }
    pub(super) fn place_flag_has_color_transform(&self) -> bool {
        self.bit(1 << 11)
    }
    pub(super) fn place_flag_has_matrix(&self) -> bool {
        self.bit(1 << 10)
    }
    pub(super) fn place_flag_has_character(&self) -> bool {
        self.bit(1 << 9)
    }
    pub(super) fn place_flag_move(&self) -> bool {
        self.bit(1 << 8)
    }
    pub(super) fn reserved(&self) -> bool {
        self.bit(1 << 7)
    }
    pub(super) fn place_flag_opaque_background(&self) -> bool {
        self.bit(1 << 6)
    }
    pub(super) fn place_flag_has_visible(&self) -> bool {
        self.bit(1 << 5)
    }
    pub(super) fn place_flag_has_image(&self) -> bool {
        self.bit(1 << 4)
    }
    pub(super) fn place_flag_has_class_name(&self) -> bool {
        self.bit(1 << 3)
    }
    pub(super) fn place_flag_has_cache_as_bitmap(&self) -> bool {
        self.bit(1 << 2)
    }
    pub(super) fn place_flag_has_blend_mode(&self) -> bool {
        self.bit(1 << 1)
    }
    pub(super) fn place_flag_has_filter_list(&self) -> bool {
        self.bit(1)
    }
}

/// Flag-header phase of [`PlaceObject3Tag::from_data`].
pub(super) fn read_place_flags(
    sis: &mut SwfInputStream<'_>,
) -> Result<Place3Flags, EndOfStreamException> {
    let mut bits: u16 = 0;
    for i in 0..16 {
        if sis.read_ub(1)? == 1 {
            bits |= 1 << (15 - i);
        }
    }
    Ok(Place3Flags(bits))
}

/// Result of the conditional-tail phase of
/// [`PlaceObject3Tag::from_data`].
pub(super) struct PlaceConditionalValues {
    pub(super) surface_filter_list: Option<Vec<Option<Filter>>>,
    pub(super) blend_mode: i32,
    pub(super) bitmap_cache: i32,
    pub(super) bitmap_cache_bug: bool,
    pub(super) visible: i32,
    pub(super) background_color: Option<Rgba>,
    pub(super) clip_actions: Option<ClipActions>,
}

/// Conditional-tail phase of [`PlaceObject3Tag::from_data`].
pub(super) fn read_place_conditional_flags(
    sis: &mut SwfInputStream<'_>,
    data: &ByteArrayRange,
    flags: &Place3Flags,
) -> Result<PlaceConditionalValues, EndOfStreamException> {
    let surface_filter_list = if flags.place_flag_has_filter_list() {
        Some(sis.read_filter_list()?)
    } else {
        None
    };
    let blend_mode = if flags.place_flag_has_blend_mode() {
        sis.read_ui8()?
    } else {
        0
    };
    let (bitmap_cache, bitmap_cache_bug) = if flags.place_flag_has_cache_as_bitmap() {
        // Java catches EndOfStreamException:
        // bug flag set, value 1.
        match sis.read_ui8() {
            Ok(v) => (v, false),
            Err(_) => (1, true),
        }
    } else {
        (0, false)
    };
    let visible = if flags.place_flag_has_visible() {
        sis.read_ui8()?
    } else {
        0
    };
    let background_color = if flags.place_flag_opaque_background() {
        Some(sis.read_rgba()?)
    } else {
        None
    };
    let clip_actions = if flags.place_flag_has_clip_actions() {
        Some(PlaceObject2Tag::read_clip_actions(sis, data)?)
    } else {
        None
    };
    Ok(PlaceConditionalValues {
        surface_filter_list,
        blend_mode,
        bitmap_cache,
        bitmap_cache_bug,
        visible,
        background_color,
        clip_actions,
    })
}
