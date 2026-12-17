// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.types.CLIPEVENTFLAGS`
//! (flag fields + `isClear`; event-name helpers
//! deferred with `CLIPACTIONRECORD` rendering).

/// Clip event flags (Java `CLIPEVENTFLAGS`).
#[allow(
    clippy::struct_excessive_bools,
    reason = "Java CLIPEVENTFLAGS fields are individual event booleans"
)]
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ClipEventFlags {
    /// Key up event (Java `clipEventKeyUp`).
    pub clip_event_key_up: bool,
    /// Key down event (Java `clipEventKeyDown`).
    pub clip_event_key_down: bool,
    /// Mouse up event (Java `clipEventMouseUp`).
    pub clip_event_mouse_up: bool,
    /// Mouse down event (Java `clipEventMouseDown`).
    pub clip_event_mouse_down: bool,
    /// Mouse move event (Java `clipEventMouseMove`).
    pub clip_event_mouse_move: bool,
    /// Unload event (Java `clipEventUnload`).
    pub clip_event_unload: bool,
    /// Enter frame event (Java
    /// `clipEventEnterFrame`).
    pub clip_event_enter_frame: bool,
    /// Load event (Java `clipEventLoad`).
    pub clip_event_load: bool,
    /// Drag over event (Java `clipEventDragOver`).
    pub clip_event_drag_over: bool,
    /// Roll out event (Java `clipEventRollOut`).
    pub clip_event_roll_out: bool,
    /// Roll over event (Java `clipEventRollOver`).
    pub clip_event_roll_over: bool,
    /// Release outside event (Java
    /// `clipEventReleaseOutside`).
    pub clip_event_release_outside: bool,
    /// Release event (Java `clipEventRelease`).
    pub clip_event_release: bool,
    /// Press event (Java `clipEventPress`).
    pub clip_event_press: bool,
    /// Initialize event (Java `clipEventInitialize`).
    pub clip_event_initialize: bool,
    /// Data event (Java `clipEventData`).
    pub clip_event_data: bool,
    /// Reserved UB[5] (Java `reserved`, SWF v6+
    /// tail — reader deferred, see bit_reads).
    pub reserved: i32,
    /// Construct event (Java `clipEventConstruct`).
    pub clip_event_construct: bool,
    /// Key press event (Java `clipEventKeyPress`).
    pub clip_event_key_press: bool,
    /// Drag out event (Java `clipEventDragOut`).
    pub clip_event_drag_out: bool,
    /// Reserved2 UB[8] (Java `reserved2`).
    pub reserved2: i32,
}

impl ClipEventFlags {
    /// Whether no event is flagged (Java `isClear`:
    /// every `clipEvent*` field false, reserved fields
    /// not consulted).
    #[must_use]
    pub fn is_clear(&self) -> bool {
        !self.clip_event_key_up
            && !self.clip_event_key_down
            && !self.clip_event_mouse_up
            && !self.clip_event_mouse_down
            && !self.clip_event_mouse_move
            && !self.clip_event_unload
            && !self.clip_event_enter_frame
            && !self.clip_event_load
            && !self.clip_event_drag_over
            && !self.clip_event_roll_out
            && !self.clip_event_roll_over
            && !self.clip_event_release_outside
            && !self.clip_event_release
            && !self.clip_event_press
            && !self.clip_event_initialize
            && !self.clip_event_data
            && !self.clip_event_construct
            && !self.clip_event_key_press
            && !self.clip_event_drag_out
    }
}
