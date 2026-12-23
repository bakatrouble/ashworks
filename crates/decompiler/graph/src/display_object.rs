// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `flash/action/DisplayObject.java`: display
//! object runtime state (display list, frame
//! counters, drag/pause flags) extending
//! `ActionScriptObject` — embedded as the first
//! field (`object`) in the port.
//!
//! `callFunction`/`callFrame` are upstream TODO
//! stubs returning `undefined` / no-op; ported as
//! written.

use std::collections::HashMap;

use super::action_script_object::ActionScriptObject;
use super::local_data_area::ScriptValue;

/// Display object (Java `DisplayObject`).
#[derive(Debug, Clone)]
pub struct DisplayObject {
    /// Base object state (Java superclass fields).
    pub object: ActionScriptObject,
    /// Display list by depth (Java `displayList`).
    pub display_list: HashMap<i32, ScriptValue>,
    /// Total frames (Java `totalFrames`, default 1).
    pub total_frames: i32,
    /// Current frame (Java `currentFrame`, default 1).
    pub current_frame: i32,
    /// Paused (Java `paused`).
    pub paused: bool,
    /// Dragging (Java `dragging`).
    pub dragging: bool,
}

impl Default for DisplayObject {
    fn default() -> Self {
        Self::new()
    }
}

impl DisplayObject {
    /// Constructs a display object (Java implicit
    /// constructor defaults).
    #[must_use]
    pub fn new() -> Self {
        Self {
            object: ActionScriptObject::new(),
            display_list: HashMap::new(),
            total_frames: 1,
            current_frame: 1,
            paused: false,
            dragging: false,
        }
    }

    /// Starts drag (Java `startDrag`).
    pub fn start_drag(&mut self) {
        self.dragging = true;
    }

    /// Stops drag (Java `stopDrag`).
    pub fn stop_drag(&mut self) {
        self.dragging = false;
    }

    /// Current frame (Java `getCurrentFrame`).
    #[must_use]
    pub fn get_current_frame(&self) -> i32 {
        self.current_frame
    }

    /// Total frames (Java `getTotalFrames`).
    #[must_use]
    pub fn get_total_frames(&self) -> i32 {
        self.total_frames
    }

    /// Goes to a frame label (Java `gotoLabel`;
    /// upstream TODO no-op).
    pub fn goto_label(&mut self, _label: &str) {}

    /// Goes to a frame, clamped to
    /// `[1, totalFrames]` (Java `gotoFrame`).
    pub fn goto_frame(&mut self, frame: i32) {
        let frame = frame.clamp(1, self.total_frames.max(1));
        self.current_frame = frame;
    }

    /// Pauses (Java `pause`).
    pub fn pause(&mut self) {
        self.paused = true;
    }

    /// Plays (Java `play`).
    pub fn play(&mut self) {
        self.paused = false;
    }

    /// Calls a function (Java `callFunction`;
    /// upstream TODO returns `undefined`).
    pub fn call_function(
        &mut self,
        _function_address: i64,
        _function_length: i64,
        _args: &[ScriptValue],
        _reg_names: &HashMap<i32, String>,
        _this_obj: &ScriptValue,
    ) -> ScriptValue {
        ScriptValue::undefined()
    }

    /// Calls a frame (Java `callFrame`; upstream
    /// TODO no-op).
    pub fn call_frame(&mut self, _frame: i32) {}

    /// Adds to the display list (Java
    /// `addToDisplayList`).
    pub fn add_to_display_list(&mut self, depth: i32, obj: ScriptValue) {
        self.display_list.insert(depth, obj);
    }

    /// Removes from the display list (Java
    /// `removeFromDisplayList`; `undefined` where
    /// Java returns `null`).
    pub fn remove_from_display_list(&mut self, depth: i32) -> ScriptValue {
        self.display_list
            .remove(&depth)
            .unwrap_or_else(ScriptValue::undefined)
    }

    /// Gets from the display list (Java
    /// `getFromDisplayList`; `undefined` where
    /// Java returns `null`).
    #[must_use]
    pub fn get_from_display_list(&self, depth: i32) -> ScriptValue {
        self.display_list
            .get(&depth)
            .cloned()
            .unwrap_or_else(ScriptValue::undefined)
    }
}
