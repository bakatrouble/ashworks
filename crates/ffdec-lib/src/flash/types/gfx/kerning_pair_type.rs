// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.types.gfx.KerningPairType`
//! (parse side; `write` deferred with GFx
//! serialization).

use crate::flash::end_of_stream_exception::EndOfStreamException;

use super::gfx_input_stream::GFxInputStream;

/// Kerning pair (Java `KerningPairType`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct KerningPairType {
    /// First char code (Java `char1`).
    pub char1: i32,
    /// Second char code (Java `char2`).
    pub char2: i32,
    /// Advance adjustment (Java `advance`).
    pub advance: i32,
}

impl KerningPairType {
    /// Constructs from stream (Java `(sis)`
    /// constructor).
    pub fn from_data(sis: &mut GFxInputStream) -> Result<Self, EndOfStreamException> {
        Ok(Self {
            char1: sis.read_ui16()?,
            char2: sis.read_ui16()?,
            advance: sis.read_si16()?,
        })
    }
}
