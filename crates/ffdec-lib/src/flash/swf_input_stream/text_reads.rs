// SPDX-License-Identifier: LGPL-3.0-or-later
//! Layout split of `bit_reads`: RGBA /
//! CLIPEVENTFLAGS / text-format-record readers.

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::types::clip_event_flags::ClipEventFlags;
use crate::flash::types::rgba::Rgba;
use crate::flash::types::text::format::control_text_format_record::ControlTextFormatRecord;
use crate::flash::types::text::format::end_text_format_record::EndTextFormatRecord;
use crate::flash::types::text::format::text_format_record::TextFormatRecord;
use crate::flash::types::text::format::text_text_format_record::TextTextFormatRecord;

use super::SwfInputStream;

impl SwfInputStream<'_> {
    /// Reads one RGBA (Java `readRGBA`).
    pub fn read_rgba(&mut self) -> Result<Rgba, EndOfStreamException> {
        Ok(Rgba {
            red: self.read_ui8()?,
            green: self.read_ui8()?,
            blue: self.read_ui8()?,
            alpha: self.read_ui8()?,
        })
    }

    /// Reads one CLIPEVENTFLAGS (Java
    /// `readCLIPEVENTFLAGS`). Documented
    /// deferral: the SWF v6+ tail (reserved UB[5],
    /// construct/keyPress/dragOut, reserved2 UB[8])
    /// is not read — the port stream carries no SWF
    /// version.
    pub fn read_clip_event_flags(&mut self) -> Result<ClipEventFlags, EndOfStreamException> {
        Ok(ClipEventFlags::from_raw(
            ClipEventFlags::bit(self.read_ub(1)? == 1, ClipEventFlags::KEY_UP_FLAG)
                | ClipEventFlags::bit(self.read_ub(1)? == 1, ClipEventFlags::KEY_DOWN_FLAG)
                | ClipEventFlags::bit(self.read_ub(1)? == 1, ClipEventFlags::MOUSE_UP_FLAG)
                | ClipEventFlags::bit(self.read_ub(1)? == 1, ClipEventFlags::MOUSE_DOWN_FLAG)
                | ClipEventFlags::bit(self.read_ub(1)? == 1, ClipEventFlags::MOUSE_MOVE_FLAG)
                | ClipEventFlags::bit(self.read_ub(1)? == 1, ClipEventFlags::UNLOAD_FLAG)
                | ClipEventFlags::bit(self.read_ub(1)? == 1, ClipEventFlags::ENTER_FRAME_FLAG)
                | ClipEventFlags::bit(self.read_ub(1)? == 1, ClipEventFlags::LOAD_FLAG)
                | ClipEventFlags::bit(self.read_ub(1)? == 1, ClipEventFlags::DRAG_OVER_FLAG)
                | ClipEventFlags::bit(self.read_ub(1)? == 1, ClipEventFlags::ROLL_OUT_FLAG)
                | ClipEventFlags::bit(self.read_ub(1)? == 1, ClipEventFlags::ROLL_OVER_FLAG)
                | ClipEventFlags::bit(self.read_ub(1)? == 1, ClipEventFlags::RELEASE_OUTSIDE_FLAG)
                | ClipEventFlags::bit(self.read_ub(1)? == 1, ClipEventFlags::RELEASE_FLAG)
                | ClipEventFlags::bit(self.read_ub(1)? == 1, ClipEventFlags::PRESS_FLAG)
                | ClipEventFlags::bit(self.read_ub(1)? == 1, ClipEventFlags::INITIALIZE_FLAG)
                | ClipEventFlags::bit(self.read_ub(1)? == 1, ClipEventFlags::DATA_FLAG),
            0,
            0,
        ))
    }

    /// Reads one text-format record (Java
    /// `readTextFormatRecord`).
    pub fn read_text_format_record(&mut self) -> Result<TextFormatRecord, EndOfStreamException> {
        let control_flag = self.read_ub(1)?;
        if control_flag == 0 {
            #[expect(
                clippy::cast_possible_truncation,
                reason = "(int) cast of the 7-bit UB length (always fits)"
            )]
            let length = self.read_ub(7)? as i32;
            if length > 0 {
                let bytes = self.read_bytes(length * 2);
                let half: Vec<u8> = bytes.iter().step_by(2).copied().collect();
                return Ok(TextFormatRecord::Text(TextTextFormatRecord {
                    text: String::from_utf8_lossy(&half).into_owned(),
                }));
            }
            return Ok(TextFormatRecord::End(EndTextFormatRecord));
        }
        #[expect(
            clippy::cast_possible_truncation,
            reason = "(int) cast of the 7-bit UB control type (always fits)"
        )]
        let control_type = self.read_ub(7)? as i32;
        let mut record = ControlTextFormatRecord::new();
        record.record_type = control_type;
        match control_type {
            ControlTextFormatRecord::TYPE_STYLE => {
                record.style = self.read_ui8()?;
            }
            ControlTextFormatRecord::TYPE_FONT_ID => {
                record.font_id = self.read_ui16()?;
            }
            ControlTextFormatRecord::TYPE_FONT_HEIGHT => {
                record.font_height = self.read_ui16()?;
            }
            ControlTextFormatRecord::TYPE_COLOR => {
                record.color = self.read_rgba()?;
            }
            ControlTextFormatRecord::TYPE_SCRIPT => {
                record.script = self.read_ui8()?;
            }
            ControlTextFormatRecord::TYPE_KERNING => {
                record.kerning = self.read_si16()?;
            }
            ControlTextFormatRecord::TYPE_ALIGN => {
                record.align = self.read_ui8()?;
            }
            ControlTextFormatRecord::TYPE_INDENT => {
                record.indent = self.read_si16()?;
            }
            ControlTextFormatRecord::TYPE_LEFT_MARGIN => {
                record.left_margin = self.read_si16()?;
            }
            ControlTextFormatRecord::TYPE_RIGHT_MARGIN => {
                record.right_margin = self.read_si16()?;
            }
            ControlTextFormatRecord::TYPE_LINE_SPACE => {
                record.line_space = self.read_si16()?;
            }
            _ => {}
        }
        Ok(TextFormatRecord::Control(record))
    }

    /// Reads text-format records until the end
    /// marker (Java `readTextFormatRecords`; the
    /// end record itself is not included).
    pub fn read_text_format_records(
        &mut self,
    ) -> Result<Vec<TextFormatRecord>, EndOfStreamException> {
        let mut records: Vec<TextFormatRecord> = Vec::new();
        loop {
            let record = self.read_text_format_record()?;
            if matches!(record, TextFormatRecord::End(_)) {
                break;
            }
            records.push(record);
        }
        Ok(records)
    }
}
