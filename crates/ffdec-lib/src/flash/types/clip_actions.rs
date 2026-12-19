// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.types.CLIPACTIONS` and
//! `CLIPACTIONRECORD` (record parsing landed in 6e-86
//! on top of the AS1/2 reader).
//!
//! Documented deviations:
//! - The port tag reader (`PlaceObject2Tag::read_clip_actions`)
//!   consumes only the 16 base bits of `allEventFlags`
//!   (the stream carries no SWF version — pre-existing
//!   deferral), so for SWF v6+ `records()` first skips
//!   the 2-byte all-flags tail (`reserved` UB5 +
//!   construct/keyPress/dragOut + `reserved2` UB8) that
//!   Java's `readCLIPEVENTFLAGS` would have consumed,
//!   and the stored `all_event_flags` tail fields stay
//!   false (use `calculate_all_event_flags`).
//! - Truncated trailing records are dropped silently
//!   (Java throws `EndOfStreamException` during tag
//!   parsing; the port parses records on demand from
//!   already-stored bytes).
//! - `getActions` reads a fresh list per call (Java
//!   `SWF.getCachedActionList` cache not modeled, as
//!   with `DoInitActionTag::actions`).

use crate::flash::action::ActionList;
use crate::flash::action::reader::read_action_list_from_bytes;
use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;

use super::clip_event_flags::ClipEventFlags;

/// Clip actions block (Java `CLIPACTIONS`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipActions {
    /// Reserved UI16 (Java `reserved`).
    pub reserved: i32,
    /// All event flags (Java `allEventFlags`).
    pub all_event_flags: ClipEventFlags,
    /// Raw clip-action records payload (Java
    /// `clipActionRecords` bytes after the header;
    /// parse with `records()`).
    pub records_data: ByteArrayRange,
}

impl ClipActions {
    /// Fresh block with empty records (Java
    /// no-arg constructor defaults).
    #[must_use]
    pub fn new() -> Self {
        Self {
            reserved: 0,
            all_event_flags: ClipEventFlags::default(),
            records_data: ByteArrayRange::empty(),
        }
    }

    /// Parses the clip-action records (Java
    /// `readCLIPACTIONS` record loop over
    /// `readCLIPACTIONRECORD`: clear-flags records
    /// terminate the list). `version` is the SWF
    /// version (Java `swf.version` gates the v6+
    /// flags tail).
    #[must_use]
    pub fn records(&self, version: i32) -> Vec<ClipActionRecord> {
        let data = self.records_data.get_range_data();
        let mut sis = SwfInputStream::new(&data);
        if version >= 6 {
            // Skip the allEventFlags tail the port
            // tag reader did not consume (see the
            // module doc).
            let _ = sis.read_bytes(2);
        }
        let mut records = Vec::new();
        loop {
            if sis.available() < 2 {
                break;
            }
            let Ok(event_flags) = read_record_flags(&mut sis, version) else {
                break;
            };
            if event_flags.is_clear() {
                break;
            }
            let Ok(mut size) = sis.read_ui32() else {
                break;
            };
            let mut key_code = None;
            if event_flags.clip_event_key_press {
                match sis.read_ui8() {
                    Ok(code) => {
                        key_code = Some(code);
                        size -= 1;
                    }
                    Err(_) => break,
                }
            }
            if size < 0 || size > sis.available() {
                break;
            }
            let Ok(bytes) = sis.read_bytes_ex(size) else {
                break;
            };
            records.push(ClipActionRecord {
                event_flags,
                key_code,
                action_bytes: ByteArrayRange::new(bytes.into()),
            });
        }
        records
    }

    /// Recomputes the union of record flags (Java
    /// `calculateAllEventFlags` reflective OR over the
    /// `clipEvent*` fields).
    #[must_use]
    pub fn calculate_all_event_flags(&self, version: i32) -> ClipEventFlags {
        let mut flags = ClipEventFlags::default();
        for record in self.records(version) {
            let record_flags = &record.event_flags;
            flags.clip_event_key_up |= record_flags.clip_event_key_up;
            flags.clip_event_key_down |= record_flags.clip_event_key_down;
            flags.clip_event_mouse_up |= record_flags.clip_event_mouse_up;
            flags.clip_event_mouse_down |= record_flags.clip_event_mouse_down;
            flags.clip_event_mouse_move |= record_flags.clip_event_mouse_move;
            flags.clip_event_unload |= record_flags.clip_event_unload;
            flags.clip_event_enter_frame |= record_flags.clip_event_enter_frame;
            flags.clip_event_load |= record_flags.clip_event_load;
            flags.clip_event_drag_over |= record_flags.clip_event_drag_over;
            flags.clip_event_roll_out |= record_flags.clip_event_roll_out;
            flags.clip_event_roll_over |= record_flags.clip_event_roll_over;
            flags.clip_event_release_outside |= record_flags.clip_event_release_outside;
            flags.clip_event_release |= record_flags.clip_event_release;
            flags.clip_event_press |= record_flags.clip_event_press;
            flags.clip_event_initialize |= record_flags.clip_event_initialize;
            flags.clip_event_data |= record_flags.clip_event_data;
            flags.clip_event_construct |= record_flags.clip_event_construct;
            flags.clip_event_key_press |= record_flags.clip_event_key_press;
            flags.clip_event_drag_out |= record_flags.clip_event_drag_out;
        }
        flags
    }
}

impl Default for ClipActions {
    fn default() -> Self {
        Self::new()
    }
}

/// One clip-action record (Java `CLIPACTIONRECORD`
/// stream-constructor core: event flags, optional
/// key code, action bytes).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipActionRecord {
    /// Event flags (Java `eventFlags`).
    pub event_flags: ClipEventFlags,
    /// Key code for key-press records (Java
    /// `keyCode`, present when `clipEventKeyPress`).
    pub key_code: Option<i32>,
    /// Action bytes (Java `actionBytes`).
    pub action_bytes: ByteArrayRange,
}

impl ClipActionRecord {
    /// Empty record (Java no-arg constructor).
    #[must_use]
    pub fn new() -> Self {
        Self {
            event_flags: ClipEventFlags::default(),
            key_code: None,
            action_bytes: ByteArrayRange::empty(),
        }
    }

    /// Reads the actions (Java `getActions` over
    /// `SWF.getCachedActionList`; cache not modeled —
    /// see the module doc).
    #[must_use]
    pub fn get_actions(&self, version: i32) -> ActionList {
        read_action_list_from_bytes(&self.action_bytes.get_range_data(), version)
    }

    /// Key code to display name (Java static
    /// `keyToString`).
    #[must_use]
    pub fn key_to_string(key: i32) -> String {
        key_to_string(key)
    }

    /// Display name to key code (Java static
    /// `stringToKey`).
    #[must_use]
    pub fn string_to_key(text: &str) -> Option<i32> {
        string_to_key(text)
    }
}

/// Key names by code (Java `KEYNAMES`; `None`
/// slots are unnamed codes).
pub const KEY_NAMES: [Option<&str>; 33] = [
    None,
    Some("<Left>"),
    Some("<Right>"),
    Some("<Home>"),
    Some("<End>"),
    Some("<Insert>"),
    Some("<Delete>"),
    None,
    Some("<Backspace>"),
    None,
    None,
    None,
    None,
    Some("<Enter>"),
    Some("<Up>"),
    Some("<Down>"),
    Some("<PageUp>"),
    Some("<PageDown>"),
    Some("<Tab>"),
    Some("<Escape>"),
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    Some("<Space>"),
];

/// Key code to display name (Java
/// `CLIPACTIONRECORD.keyToString`): named codes
/// use [`KEY_NAMES`], others render as the raw
/// character (Java `(char) key` cast, lossy over
/// one UTF-16 unit in the port).
#[must_use]
pub fn key_to_string(key: i32) -> String {
    if key > 0
        && let Some(Some(name)) = KEY_NAMES.get(usize::try_from(key).unwrap_or(usize::MAX))
    {
        return (*name).to_string();
    }
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Java (char) cast truncates to one UTF-16 unit"
    )]
    let unit = key as u16;
    String::from_utf16_lossy(&[unit])
}

/// Display name to key code (Java
/// `CLIPACTIONRECORD.stringToKey`).
#[must_use]
pub fn string_to_key(text: &str) -> Option<i32> {
    for (index, name) in KEY_NAMES.iter().enumerate() {
        if let Some(name) = name
            && *name == text
        {
            return i32::try_from(index).ok();
        }
    }
    let mut units = text.encode_utf16();
    match (units.next(), units.next()) {
        (Some(unit), None) => Some(i32::from(unit)),
        _ => None,
    }
}

impl Default for ClipActionRecord {
    fn default() -> Self {
        Self::new()
    }
}

/// Reads one record's flags (Java
/// `readCLIPEVENTFLAGS` with the `swf.version >= 6 &&
/// available() > 0` tail gate).
fn read_record_flags(
    sis: &mut SwfInputStream<'_>,
    version: i32,
) -> Result<ClipEventFlags, EndOfStreamException> {
    let mut flags = sis.read_clip_event_flags()?;
    if version >= 6 && sis.available() > 0 {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "Java (int) cast of the UB5/UB8 fields (always fits)"
        )]
        {
            flags.reserved = sis.read_ub(5)? as i32;
        }
        flags.clip_event_construct = sis.read_ub(1)? == 1;
        flags.clip_event_key_press = sis.read_ub(1)? == 1;
        flags.clip_event_drag_out = sis.read_ub(1)? == 1;
        #[expect(
            clippy::cast_possible_truncation,
            reason = "Java (int) cast of the UB5/UB8 fields (always fits)"
        )]
        {
            flags.reserved2 = sis.read_ub(8)? as i32;
        }
    }
    Ok(flags)
}
