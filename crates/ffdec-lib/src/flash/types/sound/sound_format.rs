// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (constants core) of
//! `com.jpexs.decompiler.flash.types.sound.SoundFormat`.
//! The format registry objects (rate/size mappings,
//! MP3 frame parsing) are deferred; only the
//! format id constants used by tag readers port now.

/// Sound format ids (Java `SoundFormat.FORMAT_*`).
pub mod format {
    /// Uncompressed native endian (Java
    /// `FORMAT_UNCOMPRESSED_NATIVE_ENDIAN`).
    pub const UNCOMPRESSED_NATIVE_ENDIAN: i32 = 0;
    /// ADPCM (Java `FORMAT_ADPCM`).
    pub const ADPCM: i32 = 1;
    /// MP3 (Java `FORMAT_MP3`).
    pub const MP3: i32 = 2;
    /// Uncompressed little endian (Java
    /// `FORMAT_UNCOMPRESSED_LITTLE_ENDIAN`).
    pub const UNCOMPRESSED_LITTLE_ENDIAN: i32 = 3;
    /// Nellymoser 16kHz (Java
    /// `FORMAT_NELLYMOSER16KHZ`).
    pub const NELLYMOSER16KHZ: i32 = 4;
    /// Nellymoser 8kHz (Java
    /// `FORMAT_NELLYMOSER8KHZ`).
    pub const NELLYMOSER8KHZ: i32 = 5;
    /// Nellymoser (Java `FORMAT_NELLYMOSER`).
    pub const NELLYMOSER: i32 = 6;
    /// Speex (Java `FORMAT_SPEEX`).
    pub const SPEEX: i32 = 11;
}
