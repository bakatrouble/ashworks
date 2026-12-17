// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.SWFHeader` plus
//! `SWF.decodeHeader` (the 8-byte signature/version/
//! fileSize decode; Java keeps that static on `SWF`,
//! the port places it here). Decompression itself
//! (`SWF.decompress`, Harman/LZMA) is deferred to a
//! later slice.

use crate::flash::app_resources;
use crate::flash::swf_compression::SwfCompression;
use crate::flash::swf_open_exception::SwfOpenException;

/// Known SWF signatures (Java `SWF.swfSignatures`).
pub const SWF_SIGNATURES: [&str; 9] = [
    "FWS", "CWS", "ZWS", "GFX", "CFX", "ABC", "fWS", "cWS", "zWS",
];

/// SWF header information (Java `SWFHeader`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SwfHeader {
    /// Version of SWF (Java `version`; signed byte
    /// sign-extended like Java).
    pub version: i32,
    /// Uncompressed size of the file (Java `fileSize`).
    pub file_size: i64,
    /// Used compression mode (Java `compression`).
    pub compression: SwfCompression,
    /// LZMA properties (Java `lzmaProperties`).
    pub lzma_properties: Option<Vec<u8>>,
    /// ScaleForm GFx (Java `gfx`).
    pub gfx: bool,
    /// Harman SWF encryption (Java `encrypted`).
    pub encrypted: bool,
    /// Frame rate (Java `frameRate`).
    pub frame_rate: f32,
}

/// Java `SWF.decodeHeader`: decodes the first 8
/// bytes. Documented deviation: fewer than 8 bytes
/// errors with the invalid-signature resource
/// message (Java would throw an array index error).
pub fn decode_header(header_data: &[u8]) -> Result<SwfHeader, SwfOpenException> {
    let invalid = || SwfOpenException::new(&app_resources::translate("error.swf.invalid"));
    if header_data.len() < 8 {
        return Err(invalid());
    }
    let signature: String = String::from_utf8_lossy(&header_data[0..3]).into_owned();
    if !SWF_SIGNATURES.contains(&signature.as_str()) {
        return Err(invalid());
    }
    let version = i32::from(header_data[3].cast_signed());
    let file_size = i64::from(u32::from_le_bytes([
        header_data[4],
        header_data[5],
        header_data[6],
        header_data[7],
    ]));
    Ok(SwfHeader {
        version,
        file_size,
        gfx: header_data[1] == b'F' && header_data[2] == b'X',
        ..SwfHeader::default()
    })
}
