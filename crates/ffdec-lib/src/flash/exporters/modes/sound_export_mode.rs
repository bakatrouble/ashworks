// SPDX-License-Identifier: LGPL-3.0-or-later

//! Port of `SoundExportMode.java`
//! (`flash/exporters/modes/SoundExportMode.java`).

use std::fmt;

/// Export mode (Java `SoundExportMode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SoundExportMode {
    /// (Java `MP3_WAV_FLV`).
    Mp3WavFlv,
    /// (Java `FLV`).
    Flv,
    /// (Java `MP3_WAV`).
    Mp3Wav,
    /// (Java `WAV`).
    Wav,
}

impl SoundExportMode {
    /// (Java `has_mp3()`).
    #[must_use]
    pub fn has_mp3(self) -> bool {
        matches!(self, Self::Mp3WavFlv | Self::Mp3Wav)
    }
    /// (Java `has_wav()`).
    #[must_use]
    pub fn has_wav(self) -> bool {
        matches!(self, Self::Mp3WavFlv | Self::Mp3Wav | Self::Wav)
    }
    /// (Java `has_flv()`).
    #[must_use]
    pub fn has_flv(self) -> bool {
        matches!(self, Self::Mp3WavFlv | Self::Flv)
    }
}

impl fmt::Display for SoundExportMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Mp3WavFlv => "MP3_WAV_FLV",
            Self::Flv => "FLV",
            Self::Mp3Wav => "MP3_WAV",
            Self::Wav => "WAV",
        })
    }
}
