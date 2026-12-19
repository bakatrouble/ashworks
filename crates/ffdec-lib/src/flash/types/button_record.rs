// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.types.BUTTONRECORD`.
//! The `fromPlaceObject`/`toPlaceObject`
//! conversions landed FLEX-218 tags2 slice 8
//! (against `PlaceObject3Tag` — Java's sole
//! caller, `ButtonTag.java:438`, passes one;
//! `toPlaceObject`'s DefineButtonCxform override
//! needs the SWF/tag back-refs and is skipped).
//! Documented deferrals: SWF/tag back-references
//! and tree-item/frame state.

use std::collections::HashSet;
use std::fmt;

use crate::flash::types::cxform_with_alpha::CxformWithAlpha;
use crate::flash::types::filters::filter::Filter;
use crate::flash::types::has_character_id::HasCharacterId;
use crate::flash::types::matrix::Matrix;

/// Button record (Java `BUTTONRECORD`).
#[expect(
    clippy::struct_excessive_bools,
    reason = "Java BUTTONRECORD fields are individual flag booleans"
)]
#[derive(Debug, Clone)]
pub struct ButtonRecord {
    /// Reserved UB[2] (Java `reserved`).
    pub reserved: i32,
    /// Has blend mode flag (Java
    /// `buttonHasBlendMode`).
    pub button_has_blend_mode: bool,
    /// Has filter list flag (Java
    /// `buttonHasFilterList`).
    pub button_has_filter_list: bool,
    /// Hit-test state (Java `buttonStateHitTest`).
    pub button_state_hit_test: bool,
    /// Down state (Java `buttonStateDown`).
    pub button_state_down: bool,
    /// Over state (Java `buttonStateOver`).
    pub button_state_over: bool,
    /// Up state (Java `buttonStateUp`).
    pub button_state_up: bool,
    /// Character id (Java `characterId`).
    pub character_id: i32,
    /// Place depth (Java `placeDepth`).
    pub place_depth: i32,
    /// Place matrix (Java `placeMatrix`).
    pub place_matrix: Matrix,
    /// Color transform (Java `colorTransform`;
    /// DefineButton2 records only).
    pub color_transform: Option<CxformWithAlpha>,
    /// Filter list (Java `filterList`; Java null
    /// entries preserved as `None`).
    pub filter_list: Option<Vec<Option<Filter>>>,
    /// Blend mode (Java `blendMode`).
    pub blend_mode: i32,
}

impl ButtonRecord {
    /// Fresh record (Java no-arg constructor:
    /// zero/default fields).
    #[must_use]
    pub fn new() -> Self {
        Self {
            reserved: 0,
            button_has_blend_mode: false,
            button_has_filter_list: false,
            button_state_hit_test: false,
            button_state_down: false,
            button_state_over: false,
            button_state_up: false,
            character_id: 0,
            place_depth: 0,
            place_matrix: Matrix::default(),
            color_transform: None,
            filter_list: None,
            blend_mode: 0,
        }
    }

    /// Imports a place tag into this record
    /// (Java `fromPlaceObject`, BUTTONRECORD.java:284-297;
    /// Java takes `PlaceObjectTypeTag` — the port
    /// takes `PlaceObject3Tag`, Java's sole caller
    /// shape (`ButtonTag.java:438`) and the
    /// `toPlaceObject` return type. A null Java
    /// color transform (flag off) imports as a
    /// default `CXFORMWITHALPHA`; a null matrix
    /// imports as the default matrix).
    pub fn from_place_object(
        &mut self,
        place_object: &crate::flash::tags::place_object3_tag::PlaceObject3Tag,
    ) {
        self.place_depth = place_object.depth;
        self.character_id = place_object.character_id;
        self.color_transform = Some(
            match (
                place_object.place_flag_has_color_transform,
                &place_object.color_transform,
            ) {
                (true, Some(cxform)) => CxformWithAlpha::copy_of(cxform),
                _ => CxformWithAlpha::default(),
            },
        );
        self.place_matrix = match (place_object.place_flag_has_matrix, &place_object.matrix) {
            (true, Some(matrix)) => Matrix::copy_from(matrix),
            _ => Matrix::default(),
        };
        self.blend_mode = place_object.blend_mode;
        self.button_has_blend_mode = self.blend_mode > 0;
        self.filter_list = place_object
            .surface_filter_list
            .clone()
            .filter(|_| place_object.place_flag_has_filter_list);
        self.button_has_filter_list = self
            .filter_list
            .as_ref()
            .is_some_and(|list| !list.is_empty());
    }

    /// Converts this record to a place tag (Java
    /// `toPlaceObject`, BUTTONRECORD.java:301-339;
    /// the DefineButtonCxform color-transform
    /// override needs `getTag()`/SWF back-refs
    /// and is skipped — documented).
    #[must_use]
    pub fn to_place_object(&self) -> crate::flash::tags::place_object3_tag::PlaceObject3Tag {
        let mut place_tag = crate::flash::tags::place_object3_tag::PlaceObject3Tag::new();
        place_tag.depth = self.place_depth;
        place_tag.character_id = self.character_id;
        place_tag.place_flag_has_character = true;
        if let Some(color_transform) = &self.color_transform {
            place_tag.color_transform = Some(CxformWithAlpha::copy_of(color_transform));
            place_tag.place_flag_has_color_transform = true;
        }
        place_tag.matrix = Some(Matrix::copy_from(&self.place_matrix));
        place_tag.place_flag_has_matrix = true;
        if self.button_has_blend_mode {
            place_tag.blend_mode = self.blend_mode;
            place_tag.place_flag_has_blend_mode = true;
        }
        if self.button_has_filter_list {
            place_tag.surface_filter_list.clone_from(&self.filter_list);
            place_tag.place_flag_has_filter_list = true;
        }
        place_tag
    }

    /// Copy constructor (Java `BUTTONRECORD(source)`;
    /// matrix deep-copied via `Matrix::copy_from`,
    /// color transform copied, filter list cloned —
    /// Java `Helper.deepCopy`).
    #[must_use]
    pub fn copy_from(source: &Self) -> Self {
        Self {
            reserved: source.reserved,
            button_has_blend_mode: source.button_has_blend_mode,
            button_has_filter_list: source.button_has_filter_list,
            button_state_hit_test: source.button_state_hit_test,
            button_state_down: source.button_state_down,
            button_state_over: source.button_state_over,
            button_state_up: source.button_state_up,
            character_id: source.character_id,
            place_depth: source.place_depth,
            place_matrix: Matrix::copy_from(&source.place_matrix),
            color_transform: source
                .color_transform
                .as_ref()
                .map(CxformWithAlpha::copy_of),
            filter_list: source.filter_list.clone(),
            blend_mode: source.blend_mode,
        }
    }
}

impl Default for ButtonRecord {
    fn default() -> Self {
        Self::new()
    }
}

/// Button "up" frame index (Java
/// `ButtonTag.FRAME_UP`).
pub const FRAME_UP: i32 = 0;
/// Button "over" frame index (Java
/// `ButtonTag.FRAME_OVER`).
pub const FRAME_OVER: i32 = 1;
/// Button "down" frame index (Java
/// `ButtonTag.FRAME_DOWN`).
pub const FRAME_DOWN: i32 = 2;
/// Button hit-test frame index (Java
/// `ButtonTag.FRAME_HITTEST`).
pub const FRAME_HITTEST: i32 = 3;

/// Empty button frames (Java
/// `ButtonTag.getEmptyFrames`, ButtonTag.java:354-375):
/// all four states minus those present on any
/// record.
#[must_use]
pub fn button_empty_frames(records: &[ButtonRecord]) -> HashSet<i32> {
    let mut ret: HashSet<i32> = HashSet::from([FRAME_UP, FRAME_OVER, FRAME_DOWN, FRAME_HITTEST]);
    for record in records {
        if record.button_state_up {
            ret.remove(&FRAME_UP);
        }
        if record.button_state_over {
            ret.remove(&FRAME_OVER);
        }
        if record.button_state_down {
            ret.remove(&FRAME_DOWN);
        }
        if record.button_state_hit_test {
            ret.remove(&FRAME_HITTEST);
        }
    }
    ret
}

impl HasCharacterId for ButtonRecord {
    fn get_character_id(&self) -> i32 {
        self.character_id
    }

    fn set_character_id(&mut self, character_id: i32) {
        self.character_id = character_id;
    }
}

impl fmt::Display for ButtonRecord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut state = String::new();
        if self.button_state_down {
            state.push_str("down ");
        }
        if self.button_state_hit_test {
            state.push_str("hit ");
        }
        if self.button_state_over {
            state.push_str("over ");
        }
        if self.button_state_up {
            state.push_str("up ");
        }
        write!(
            f,
            "BUTTONRECORD (chid: {}, dpt: {}, state: {})",
            self.character_id,
            self.place_depth,
            state.trim()
        )
    }
}
