// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.types.BUTTONRECORD`.
//! Documented deferrals: SWF/tag back-references,
//! tree-item/frame state, and the
//! `fromPlaceObject`/`toPlaceObject` conversions
//! (land with the button export slice).

use std::fmt;

use crate::flash::types::cxform_with_alpha::CxformWithAlpha;
use crate::flash::types::filters::filter::Filter;
use crate::flash::types::has_character_id::HasCharacterId;
use crate::flash::types::matrix::Matrix;

/// Button record (Java `BUTTONRECORD`).
#[allow(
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
