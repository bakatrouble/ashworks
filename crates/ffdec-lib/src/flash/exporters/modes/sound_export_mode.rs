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

#[cfg(test)]
mod tests {
    use super::SoundExportMode;

    #[test]
    fn java_names_round_trip() {
        assert_eq!(SoundExportMode::Mp3WavFlv.to_string(), "MP3_WAV_FLV");
        assert_eq!(SoundExportMode::Flv.to_string(), "FLV");
        assert_eq!(SoundExportMode::Mp3Wav.to_string(), "MP3_WAV");
        assert_eq!(SoundExportMode::Wav.to_string(), "WAV");
    }
}
