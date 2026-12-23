// SPDX-License-Identifier: LGPL-3.0-or-later
//! Sound format ids (Java `SoundFormat.FORMAT_*`,
//! `SoundFormat.java:53-67`).

/// Uncompressed native-endian PCM.
pub const UNCOMPRESSED_NATIVE_ENDIAN: i32 = 0;
/// ADPCM.
pub const ADPCM: i32 = 1;
/// MP3.
pub const MP3: i32 = 2;
/// Uncompressed little-endian PCM.
pub const UNCOMPRESSED_LITTLE_ENDIAN: i32 = 3;
/// Nellymoser 16 kHz.
pub const NELLYMOSER_16KHZ: i32 = 4;
/// Nellymoser 8 kHz.
pub const NELLYMOSER_8KHZ: i32 = 5;
/// Nellymoser.
pub const NELLYMOSER: i32 = 6;
/// Speex.
pub const SPEEX: i32 = 11;
