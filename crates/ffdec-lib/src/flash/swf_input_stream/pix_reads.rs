// SPDX-License-Identifier: LGPL-3.0-or-later
//! PIX15/PIX24 struct readers of
//! `SWFInputStream` (Java
//! `SWFInputStream.java:3691-3755`): the struct
//! forms of `readPIX15`/`readPIX24` plus their
//! int forms. Dump levels are dropped, as
//! elsewhere in the port.

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::types::pix15::Pix15;
use crate::flash::types::pix24::Pix24;

use super::SwfInputStream;

impl SwfInputStream<'_> {
    /// Reads one PIX15 struct value (Java
    /// `readPIX15`, SWFInputStream.java:3691-3701).
    pub fn read_pix15(&mut self) -> Result<Pix15, EndOfStreamException> {
        Ok(Pix15 {
            reserved: i32::try_from(self.read_ub(1)?).unwrap_or(0),
            red: i32::try_from(self.read_ub(5)?).unwrap_or(0),
            green: i32::try_from(self.read_ub(5)?).unwrap_or(0),
            blue: i32::try_from(self.read_ub(5)?).unwrap_or(0),
        })
    }

    /// Reads one PIX15 int value (Java
    /// `readPIX15Int`, SWFInputStream.java:3709-3718).
    pub fn read_pix15_int(&mut self) -> Result<i32, EndOfStreamException> {
        let reserved = i32::try_from(self.read_ub(1)?).unwrap_or(0);
        let red = i32::try_from(self.read_ub(5)?).unwrap_or(0);
        let green = i32::try_from(self.read_ub(5)?).unwrap_or(0);
        let blue = i32::try_from(self.read_ub(5)?).unwrap_or(0);
        Ok((reserved << 24) | (red << 19) | (green << 11) | (blue << 3))
    }

    /// Reads one PIX24 struct value (Java
    /// `readPIX24`, SWFInputStream.java:3726-3736).
    pub fn read_pix24(&mut self) -> Result<Pix24, EndOfStreamException> {
        Ok(Pix24 {
            reserved: self.read_ui8()?,
            red: self.read_ui8()?,
            green: self.read_ui8()?,
            blue: self.read_ui8()?,
        })
    }

    /// Reads one PIX24 int value (Java
    /// `readPIX24Int`, SWFInputStream.java:3744-3753).
    pub fn read_pix24_int(&mut self) -> Result<i32, EndOfStreamException> {
        let reserved = self.read_ui8()?;
        let red = self.read_ui8()?;
        let green = self.read_ui8()?;
        let blue = self.read_ui8()?;
        Ok((reserved << 24) | (red << 16) | (green << 8) | blue)
    }
}
