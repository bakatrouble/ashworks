// SPDX-License-Identifier: LGPL-3.0-or-later
//! BUTTONRECORD readers of `SWFInputStream`
//! (layout split): `readBUTTONRECORDList` /
//! `readBUTTONRECORD` ported statement-for-
//! statement (the `is_button2` flag mirrors the
//! Java `tag instanceof DefineButton2Tag` test).

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::types::button_record::ButtonRecord;

use super::SwfInputStream;

impl SwfInputStream<'_> {
    /// Reads BUTTONRECORDs until the end marker
    /// (Java `readBUTTONRECORDList`).
    pub fn read_button_record_list(
        &mut self,
        is_button2: bool,
    ) -> Result<Vec<ButtonRecord>, EndOfStreamException> {
        let mut ret: Vec<ButtonRecord> = Vec::new();
        while let Some(record) = self.read_button_record(is_button2)? {
            ret.push(record);
        }
        Ok(ret)
    }

    /// Reads one BUTTONRECORD (Java
    /// `readBUTTONRECORD`); `None` is the end
    /// marker (all flags clear and reserved 0).
    pub fn read_button_record(
        &mut self,
        is_button2: bool,
    ) -> Result<Option<ButtonRecord>, EndOfStreamException> {
        #[allow(
            clippy::cast_possible_truncation,
            reason = "Java (int) cast of the UB[2] reserved long"
        )]
        let reserved = self.read_ub(2)? as i32;
        let button_has_blend_mode = self.read_ub(1)? == 1;
        let button_has_filter_list = self.read_ub(1)? == 1;
        let button_state_hit_test = self.read_ub(1)? == 1;
        let button_state_down = self.read_ub(1)? == 1;
        let button_state_over = self.read_ub(1)? == 1;
        let button_state_up = self.read_ub(1)? == 1;
        if !button_has_blend_mode
            && !button_has_filter_list
            && !button_state_hit_test
            && !button_state_down
            && !button_state_over
            && !button_state_up
            && reserved == 0
        {
            return Ok(None);
        }
        let character_id = self.read_ui16()?;
        let place_depth = self.read_ui16()?;
        let place_matrix = self.read_matrix()?;
        let color_transform = if is_button2 {
            Some(self.read_cxform_with_alpha()?)
        } else {
            None
        };
        let filter_list = if button_has_filter_list {
            Some(self.read_filter_list()?)
        } else {
            None
        };
        let blend_mode = if button_has_blend_mode {
            self.read_ui8()?
        } else {
            0
        };
        Ok(Some(ButtonRecord {
            reserved,
            button_has_blend_mode,
            button_has_filter_list,
            button_state_hit_test,
            button_state_down,
            button_state_over,
            button_state_up,
            character_id,
            place_depth,
            place_matrix,
            color_transform,
            filter_list,
            blend_mode,
        }))
    }
}
