// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.tags.GenCommandTag`.
//! The parameter-string scanner ports over
//! `char`s (Java iterates UTF-16 code units;
//! astral characters in command strings diverge
//! — documented).

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;

use super::tag::Tag;

/// GenCommand tag (Java `GenCommandTag`).
#[expect(
    clippy::struct_excessive_bools,
    reason = "GenCommand flag bits (movie/button/graphics/global types, loop/playOnce/singleFrame repeats) are independent spec fields"
)]
#[derive(Debug, Clone)]
pub struct GenCommandTag {
    /// Base tag state (Java superclass).
    pub tag: Tag,
    /// Movie type flag (Java `typeMovie`).
    pub type_movie: bool,
    /// Button type flag (Java `typeButton`).
    pub type_button: bool,
    /// Graphics type flag (Java `typeGraphics`).
    pub type_graphics: bool,
    /// Global type flag (Java `typeGlobal`).
    pub type_global: bool,
    /// Depth (Java `depth`).
    pub depth: i32,
    /// Loop flag (Java `flagLoop`, graphics only).
    pub flag_loop: bool,
    /// Play-once flag (Java `flagPlayOnce`).
    pub flag_play_once: bool,
    /// Single-frame flag (Java `flagSingleFrame`).
    pub flag_single_frame: bool,
    /// Frame number (Java `frameNum`).
    pub frame_num: i32,
    /// Command name (Java `command`).
    pub command: String,
    /// Parameter names (Java `parameterNames`).
    pub parameter_names: Vec<String>,
    /// Parameter values (Java `commandValues`).
    pub command_values: Vec<String>,
}

impl GenCommandTag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 49;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "GenCommand";

    /// Movie type bit (Java `TYPE_MOVIE`).
    pub const TYPE_MOVIE: i32 = 0x01;
    /// Button type bit (Java `TYPE_BUTTON`).
    pub const TYPE_BUTTON: i32 = 0x02;
    /// Graphics type bit (Java `TYPE_GRAPHICS`).
    pub const TYPE_GRAPHICS: i32 = 0x04;
    /// Global type bit (Java `TYPE_GLOBAL`).
    pub const TYPE_GLOBAL: i32 = 0x08;

    /// Loop flag bit (Java `FLAG_LOOP`).
    pub const FLAG_LOOP: i32 = 0x0010;
    /// Play-once flag bit (Java `FLAG_PLAY_ONCE`).
    pub const FLAG_PLAY_ONCE: i32 = 0x0020;
    /// Single-frame flag bit (Java
    /// `FLAG_SINGLE_FRAME`).
    pub const FLAG_SINGLE_FRAME: i32 = 0x0040;

    /// Fresh tag (Java `(SWF)` constructor with
    /// field defaults; `command = "NoCommand"`).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            type_movie: false,
            type_button: false,
            type_graphics: false,
            type_global: false,
            depth: 0,
            flag_loop: false,
            flag_play_once: false,
            flag_single_frame: false,
            frame_num: 0,
            command: "NoCommand".to_string(),
            parameter_names: Vec::new(),
            command_values: Vec::new(),
        }
    }

    /// From parsed bytes (Java `(sis, data)`
    /// constructor).
    pub fn from_data(
        sis: &mut SwfInputStream<'_>,
        data: ByteArrayRange,
    ) -> Result<Self, EndOfStreamException> {
        let type_bits = sis.read_ui16()?;
        let type_movie = type_bits & Self::TYPE_MOVIE > 0;
        let type_button = type_bits & Self::TYPE_BUTTON > 0;
        let type_graphics = type_bits & Self::TYPE_GRAPHICS > 0;
        let type_global = type_bits & Self::TYPE_GLOBAL > 0;
        let depth = sis.read_ui16()?;
        let (flag_loop, flag_play_once, flag_single_frame, frame_num) = if type_graphics {
            let flags = sis.read_ui16()?;
            let frame_num = sis.read_ui16()?;
            (
                flags & Self::FLAG_LOOP > 0,
                flags & Self::FLAG_PLAY_ONCE > 0,
                flags & Self::FLAG_SINGLE_FRAME > 0,
                frame_num,
            )
        } else {
            (false, false, false, 0)
        };
        let full_command = sis.read_string()?;
        let (command, parameter_names, command_values) = parse_command_string(&full_command);
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            type_movie,
            type_button,
            type_graphics,
            type_global,
            depth,
            flag_loop,
            flag_play_once,
            flag_single_frame,
            frame_num,
            command,
            parameter_names,
            command_values,
        })
    }

    /// Reassembled command string (Java
    /// `getCommandString`).
    #[must_use]
    pub fn get_command_string(&self) -> String {
        let mut result = self.command.clone();
        result.push(' ');
        for (name, value) in self.parameter_names.iter().zip(self.command_values.iter()) {
            result.push_str(name);
            result.push_str("=\"");
            result.push_str(
                &value
                    .replace('\n', "/n")
                    .replace('\r', "/r")
                    .replace('\\', "\\\\")
                    .replace('"', "\\\""),
            );
            result.push('"');
            result.push(' ');
        }
        result
    }
}

impl Default for GenCommandTag {
    fn default() -> Self {
        Self::new()
    }
}

/// Java command-string split + parameter scan
/// (statement-for-statement; `i++` skips in the
/// Java loop preserved).
fn parse_command_string(full: &str) -> (String, Vec<String>, Vec<String>) {
    let Some(space_pos) = full.find(' ') else {
        return (full.to_string(), Vec::new(), Vec::new());
    };
    let command = full[..space_pos].to_string();
    let chars: Vec<char> = full.chars().collect();
    // Byte index of the space -> char index.
    let start = full[..space_pos].chars().count() + 1;
    let mut in_value = false;
    let mut sb = String::new();
    let mut name = String::new();
    let mut parameter_names: Vec<String> = Vec::new();
    let mut command_values: Vec<String> = Vec::new();
    let mut i = start;
    while i < chars.len() {
        let c = chars[i];
        let c_next: Option<char> = chars.get(i + 1).copied();
        if in_value {
            if c == '/' && c_next == Some('n') {
                sb.push('\n');
                i += 1;
            } else if c == '/' && c_next == Some('r') {
                sb.push('\r');
                i += 1;
            } else if c == '\\' && c_next.is_some() {
                if let Some(next) = c_next {
                    sb.push(next);
                }
                i += 1;
            } else if c == '"' {
                parameter_names.push(name.clone());
                command_values.push(sb.clone());
                sb = String::new();
                in_value = false;
                i += 1;
            } else {
                sb.push(c);
            }
        } else if c == '=' && c_next == Some('"') {
            in_value = true;
            name.clone_from(&sb);
            sb = String::new();
            i += 1;
        } else {
            sb.push(c);
        }
        i += 1;
    }
    (command, parameter_names, command_values)
}
