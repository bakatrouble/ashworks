// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.types.ZONERECORD`.

use std::fmt;

use super::zone_data::ZoneData;

/// Zone record (Java `ZONERECORD`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ZoneRecord {
    /// Zone data points (Java `zonedata`).
    pub zonedata: Vec<ZoneData>,
    /// Zone mask X (Java `zoneMaskX`).
    pub zone_mask_x: bool,
    /// Zone mask Y (Java `zoneMaskY`).
    pub zone_mask_y: bool,
}

impl fmt::Display for ZoneRecord {
    /// Java `ZONERECORD.toString`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let parts: Vec<String> = self.zonedata.iter().map(ToString::to_string).collect();
        write!(
            f,
            "[ZONERECORD data:{}, zoneMaskX:{}, zoneMaskY:{}]",
            parts.join(", "),
            if self.zone_mask_x { "true" } else { "false" },
            if self.zone_mask_y { "true" } else { "false" }
        )
    }
}
