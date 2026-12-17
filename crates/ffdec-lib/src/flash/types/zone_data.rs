// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.types.ZONEDATA`.

use std::fmt;

/// Zone data point (Java `ZONEDATA`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ZoneData {
    /// Alignment coordinate (Java
    /// `alignmentCoordinate`, FLOAT16).
    pub alignment_coordinate: f32,
    /// Range (Java `range`, FLOAT16).
    pub range: f32,
}

impl fmt::Display for ZoneData {
    /// Java `ZONEDATA.toString` (float rendering
    /// uses Rust formatting; documented —
    /// `Float.toString` differs in edge cases).
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "[ZONEDATA alignmentCoordinate={}, range={}]",
            self.alignment_coordinate, self.range
        )
    }
}
