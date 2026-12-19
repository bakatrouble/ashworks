// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.types.CLIPEVENTFLAGS`
//! (flag fields + `isClear` + `getHeader`; the
//! v6+ tail fields ride the record parser in
//! `clip_actions`).

/// Clip event flags (Java `CLIPEVENTFLAGS`).
#[expect(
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

    /// AS2 clip-event header text (Java
    /// `getHeader`): single events render
    /// `onClipEvent(name)` (later singles
    /// overwrite earlier ones), multi events
    /// render `on(name,name)` and win over singles.
    #[must_use]
    pub fn get_header(&self, key: i32, as_file_name: bool) -> String {
        let mut ret = String::new();
        let singles: [(bool, &str); 9] = [
            (self.clip_event_key_up, "keyUp"),
            (self.clip_event_key_down, "keyDown"),
            (self.clip_event_mouse_up, "mouseUp"),
            (self.clip_event_mouse_down, "mouseDown"),
            (self.clip_event_mouse_move, "mouseMove"),
            (self.clip_event_unload, "unload"),
            (self.clip_event_enter_frame, "enterFrame"),
            (self.clip_event_load, "load"),
            (self.clip_event_data, "data"),
        ];
        for (flag, name) in singles {
            if flag {
                ret = format!("onClipEvent({name})");
            }
        }
        let mut on_list: Vec<String> = Vec::new();
        let multis: [(bool, &str); 8] = [
            (self.clip_event_drag_over, "dragOver"),
            (self.clip_event_roll_out, "rollOut"),
            (self.clip_event_roll_over, "rollOver"),
            (self.clip_event_release_outside, "releaseOutside"),
            (self.clip_event_release, "release"),
            (self.clip_event_press, "press"),
            (self.clip_event_initialize, "initialize"),
            (self.clip_event_construct, "construct"),
        ];
        for (flag, name) in multis {
            if flag {
                on_list.push(name.to_string());
            }
        }
        if self.clip_event_key_press {
            let key_text = crate::flash::types::clip_actions::key_to_string(key);
            if as_file_name {
                let stripped = key_text.replace(['<', '>'], "");
                on_list.push(format!(
                    "keyPress {}",
                    crate::flash::exporters::exported_file::make_file_name(&stripped)
                ));
            } else {
                on_list.push(format!(
                    "keyPress \"{}\"",
                    crate::flash::abc::avm2::model::string_avm2_item::escape_action_script_string(
                        &key_text
                    )
                ));
            }
        }
        if self.clip_event_drag_out {
            on_list.push("dragOut".to_string());
        }
        if !on_list.is_empty() {
            ret = format!("on({})", on_list.join(","));
        }
        ret.trim().to_string()
    }
}
