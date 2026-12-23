// SPDX-License-Identifier: LGPL-3.0-or-later
//! AMF3 read seam of the port of
//! `com.jpexs.decompiler.flash.SWFInputStream`
//! (`readAmf3Object`, `SWFInputStream.java:999-1004`).

use crate::flash::amf::amf3::amf3_input_stream::{Amf3InputStream, Amf3ReadError};
use crate::flash::amf::amf3::amf3_value::Amf3Value;

use super::SwfInputStream;

impl SwfInputStream<'_> {
    /// Reads an AMF3 object (Java `readAmf3Object`): the AMF
    /// reader shares this stream's position, then the value
    /// is wrapped in an `Amf3Value` (Java dumpInfo sharing
    /// dropped with the DumpInfo port).
    pub fn read_amf3_object(&mut self) -> Result<Amf3Value, Amf3ReadError> {
        self.align_byte();
        let mut amf_input = Amf3InputStream::with_pos(self.data, self.pos);
        let value = amf_input.read_value()?;
        self.pos = amf_input.get_pos();
        Amf3Value::with_value(Some(&value)).map_err(Amf3ReadError::Message)
    }
}
