// SPDX-License-Identifier: LGPL-3.0-or-later

//! Port of `ExeExportMode.java`
//! (`flash/exporters/modes/ExeExportMode.java`).

use std::fmt;

/// Export mode (Java `ExeExportMode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ExeExportMode {
    /// (Java `WRAPPER`).
    Wrapper,
    /// (Java `PROJECTOR_WIN`).
    ProjectorWin,
    /// (Java `PROJECTOR_MAC`).
    ProjectorMac,
    /// (Java `PROJECTOR_LINUX`).
    ProjectorLinux,
}

impl fmt::Display for ExeExportMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Wrapper => "WRAPPER",
            Self::ProjectorWin => "PROJECTOR_WIN",
            Self::ProjectorMac => "PROJECTOR_MAC",
            Self::ProjectorLinux => "PROJECTOR_LINUX",
        })
    }
}
