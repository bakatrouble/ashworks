// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.tags.PlaceObject2Tag`.
//! Documented deferrals: serialization
//! (`getData`/`getDataNoScript`/`writeTagWithMatrix`),
//! the `ASMSourceContainer` script export, and
//! `CLIPACTIONS` record parsing (records kept raw
//! — see `ClipActions`).

use std::collections::{HashMap, HashSet};

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;
use crate::flash::types::clip_actions::ClipActions;
use crate::flash::types::cxform_with_alpha::CxformWithAlpha;
use crate::flash::types::has_character_id::HasCharacterId;
use crate::flash::types::matrix::Matrix;

use super::base::character_id_tag::CharacterIdTag;
use super::base::depth_tag::DepthTag;
use super::base::place_object_type_tag::PlaceObjectTypeTag;
use super::tag::Tag;
use super::tag_stub::remaining_payload_range;

/// PlaceObject2 tag (Java `PlaceObject2Tag`).
#[allow(
    clippy::struct_excessive_bools,
    reason = "Java placeFlag* fields are individual flag booleans"
)]
#[derive(Debug, Clone)]
pub struct PlaceObject2Tag {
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
    /// Depth (Java `depth`).
    pub depth: i32,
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
    /// Clip actions (Java `clipActions`; records
    /// kept raw — deferred).
    pub clip_actions: Option<ClipActions>,
}

impl PlaceObject2Tag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 26;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "PlaceObject2";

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
            depth: 0,
            character_id: 0,
            matrix: None,
            color_transform: None,
            ratio: 0,
            name: None,
            clip_depth: 0,
            clip_actions: None,
        }
    }

    /// Parts constructor (Java `(SWF, move, depth,
    /// characterId, matrix, colorTransform, ratio,
    /// name, clipDepth, clipActions)`; flags derived
    /// upstream: presence / `>= 0` tests).
    #[must_use]
    #[allow(
        clippy::too_many_arguments,
        reason = "Java parts constructor arity (11 parameters)"
    )]
    pub fn with_parts(
        tag: Tag,
        place_flag_move: bool,
        depth: i32,
        character_id: i32,
        matrix: Option<Matrix>,
        color_transform: Option<CxformWithAlpha>,
        ratio: i32,
        name: Option<String>,
        clip_depth: i32,
        clip_actions: Option<ClipActions>,
    ) -> Self {
        Self {
            place_flag_has_clip_actions: clip_actions.is_some(),
            place_flag_has_clip_depth: clip_depth >= 0,
            place_flag_has_name: name.is_some(),
            place_flag_has_ratio: ratio >= 0,
            place_flag_has_color_transform: color_transform.is_some(),
            place_flag_has_matrix: matrix.is_some(),
            place_flag_has_character: character_id >= 0,
            place_flag_move,
            tag,
            depth,
            character_id,
            matrix,
            color_transform,
            ratio,
            name,
            clip_depth,
            clip_actions,
        }
    }

    /// From parsed bytes (Java `(sis, data)`
    /// constructor; conditional field reads in
    /// upstream order).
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
        let depth = sis.read_ui16()?;
        let character_id = if place_flag_has_character {
            sis.read_ui16()?
        } else {
            0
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
        let clip_actions = if place_flag_has_clip_actions {
            Some(Self::read_clip_actions(sis, &data)?)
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
            depth,
            character_id,
            matrix,
            color_transform,
            ratio,
            name,
            clip_depth,
            clip_actions,
        })
    }

    /// Reads the CLIPACTIONS header and captures
    /// the records payload raw (Java
    /// `readCLIPACTIONS`; records parse on demand
    /// via `ClipActions::records`, 6e-86).
    pub(crate) fn read_clip_actions(
        sis: &mut SwfInputStream<'_>,
        data: &ByteArrayRange,
    ) -> Result<ClipActions, EndOfStreamException> {
        let reserved = sis.read_ui16()?;
        let all_event_flags = sis.read_clip_event_flags()?;
        let consumed = sis.get_pos();
        let available = sis.available();
        let records_data = remaining_payload_range(data, consumed, available);
        sis.skip_bytes(available);
        Ok(ClipActions {
            reserved,
            all_event_flags,
            records_data,
        })
    }

    /// Needed characters (Java
    /// `getNeededCharacters`).
    pub fn get_needed_characters(&self, needed: &mut HashSet<i32>) {
        if self.place_flag_has_character {
            needed.insert(self.character_id);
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
                format!(
                    "\"{}\"",
                    crate::flash::abc::avm2::instructions::asm_render::escape_pcode_string(&name)
                ),
            );
        }
        ret
    }
}

impl Default for PlaceObject2Tag {
    fn default() -> Self {
        Self::new()
    }
}

impl HasCharacterId for PlaceObject2Tag {
    fn get_character_id(&self) -> i32 {
        if self.place_flag_has_character {
            self.character_id
        } else {
            -1
        }
    }

    fn set_character_id(&mut self, character_id: i32) {
        if character_id >= 0 {
            self.place_flag_has_character = true;
            self.character_id = character_id;
        } else {
            self.place_flag_has_character = false;
            self.character_id = -1;
        }
    }
}

impl CharacterIdTag for PlaceObject2Tag {}

impl DepthTag for PlaceObject2Tag {
    fn get_depth(&self) -> i32 {
        self.depth
    }

    fn set_depth(&mut self, depth: i32) {
        self.depth = depth;
    }
}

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
}
