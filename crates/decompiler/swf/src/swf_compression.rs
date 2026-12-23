// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.SWFCompression`.

/// SWF compression types (Java `SWFCompression`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SwfCompression {
    /// Uncompressed (Java `NONE`).
    #[default]
    None,
    /// ZLib compressed (Java `ZLIB`).
    Zlib,
    /// LZMA compressed (Java `LZMA`).
    Lzma,
    /// Non-standard LZMA ABC (Java `LZMA_ABC`).
    LzmaAbc,
}
