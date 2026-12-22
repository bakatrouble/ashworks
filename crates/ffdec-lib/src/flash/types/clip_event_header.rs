// SPDX-License-Identifier: LGPL-3.0-or-later
//! AS2 clip-event header rendering of
//! `ClipEventFlags` (split of `clip_event_flags.rs`
//! for the layout limit).

use crate::flash::abc::avm2::model::string_avm2_item::escape_action_script_string;
use crate::flash::exporters::exported_file::make_file_name;
use crate::flash::types::clip_actions::key_to_string;

use super::clip_event_flags::ClipEventFlags;

impl ClipEventFlags {
    /// AS2 clip-event header text (Java
    /// `getHeader`): single events render
    /// `onClipEvent(name)` (later singles
    /// overwrite earlier ones), multi events
    /// render `on(name,name)` and win over singles.
    #[must_use]
    pub fn get_header(&self, key: i32, as_file_name: bool) -> String {
        let mut ret = String::new();
        let singles: [(bool, &str); 9] = [
            (self.clip_event_key_up(), "keyUp"),
            (self.clip_event_key_down(), "keyDown"),
            (self.clip_event_mouse_up(), "mouseUp"),
            (self.clip_event_mouse_down(), "mouseDown"),
            (self.clip_event_mouse_move(), "mouseMove"),
            (self.clip_event_unload(), "unload"),
            (self.clip_event_enter_frame(), "enterFrame"),
            (self.clip_event_load(), "load"),
            (self.clip_event_data(), "data"),
        ];
        for (flag, name) in singles {
            if flag {
                ret = format!("onClipEvent({name})");
            }
        }
        let mut on_list: Vec<String> = Vec::new();
        let multis: [(bool, &str); 8] = [
            (self.clip_event_drag_over(), "dragOver"),
            (self.clip_event_roll_out(), "rollOut"),
            (self.clip_event_roll_over(), "rollOver"),
            (self.clip_event_release_outside(), "releaseOutside"),
            (self.clip_event_release(), "release"),
            (self.clip_event_press(), "press"),
            (self.clip_event_initialize(), "initialize"),
            (self.clip_event_construct(), "construct"),
        ];
        for (flag, name) in multis {
            if flag {
                on_list.push(name.to_string());
            }
        }
        if self.clip_event_key_press() {
            let key_text = key_to_string(key);
            if as_file_name {
                let stripped = key_text.replace(['<', '>'], "");
                on_list.push(format!("keyPress {}", make_file_name(&stripped)));
            } else {
                on_list.push(format!(
                    "keyPress \"{}\"",
                    escape_action_script_string(&key_text)
                ));
            }
        }
        if self.clip_event_drag_out() {
            on_list.push("dragOut".to_string());
        }
        if !on_list.is_empty() {
            ret = format!("on({})", on_list.join(","));
        }
        ret.trim().to_string()
    }
}
