// SPDX-License-Identifier: LGPL-3.0-or-later

//! Port of `Font4ExportMode.java`
//! (`flash/exporters/modes/Font4ExportMode.java`).

use std::fmt;

/// Export mode (Java `Font4ExportMode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Font4ExportMode {
    /// (Java `CFF`).
    Cff,
}

impl fmt::Display for Font4ExportMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Cff => "CFF",
        })
    }
}
