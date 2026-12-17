// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (start) of
//! `com.jpexs.decompiler.flash.SWF`: header-byte
//! generation and SWF decompression. The container
//! model (tags, saving, exports) lands in later
//! slices.
//!
//! Documented deviations:
//! - Harman-encrypted signatures (`cWS`/`zWS`/`fWS`)
//!   error with the decryption resource message
//!   (`HarmanSwfEncrypt` port pending).
//! - LZMA signatures (`ZWS`, `ABC`) error (the Java
//!   LZMA decoder port is pending).
//! - The old-GFX `allowUncompressed` re-read hack
//!   (Java default branch when the declared size
//!   overruns the stream) is not ported; GFX plain
//!   payloads take the normal copy path.
//! - Java streams header+payload to an output
//!   stream (partial output visible on failure);
//!   the port returns the normalized bytes or an
//!   error, discarding partial output.
//! - ZLib failures surface as `SwfOpenException`
//!   (Java `IOException` from the inflater).

use std::io::Read;

use crate::flash::app_resources;
use crate::flash::swf_compression::SwfCompression;
use crate::flash::swf_header::{SwfHeader, decode_header};
use crate::flash::swf_open_exception::SwfOpenException;

/// Java `SWF.getHeaderBytes(compression, gfx,
/// encrypted)`.
#[must_use]
pub fn get_header_bytes(compression: SwfCompression, gfx: bool, encrypted: bool) -> [u8; 3] {
    if compression == SwfCompression::LzmaAbc {
        return *b"ABC";
    }
    let mut ret = [0u8; 3];
    ret[0] = match compression {
        SwfCompression::Lzma => b'Z',
        SwfCompression::Zlib => b'C',
        _ if gfx => b'G',
        _ => b'F',
    };
    if gfx {
        ret[1] = b'F';
        ret[2] = b'X';
    } else {
        ret[1] = b'W';
        ret[2] = b'S';
    }
    if !gfx && encrypted {
        ret[0] += 32; // to lowercase (Java)
    }
    ret
}

/// Java `SWF.decompress(is, os, allowUncompressed)`
/// over a byte slice (private upstream; public here
/// for the port's streaming-free API). Returns the
/// header (with compression recorded) and the
/// normalized uncompressed SWF bytes (rewritten
/// `FWS`-style header + payload).
pub fn decompress(
    data: &[u8],
    allow_uncompressed: bool,
) -> Result<(SwfHeader, Vec<u8>), SwfOpenException> {
    if data.len() < 8 {
        return Err(SwfOpenException::new(&app_resources::translate(
            "error.swf.headerTooShort",
        )));
    }
    let mut header = decode_header(&data[..8])?;
    let file_size = header.file_size;
    let payload_limit = usize::try_from(file_size.saturating_sub(8)).unwrap_or(usize::MAX);
    let payload = &data[8..];

    let mut out: Vec<u8> = Vec::new();
    out.extend_from_slice(&get_header_bytes(SwfCompression::None, header.gfx, false));
    out.push(u8::try_from(header.version & 0xff).unwrap_or(0));
    out.extend_from_slice(
        &u32::try_from(file_size.cast_unsigned() & 0xffff_ffff)
            .unwrap_or(0)
            .to_le_bytes(),
    );

    match data[0] {
        b'C' => {
            // CWS / CFX: copyStream(inflater, os, fileSize - 8).
            let mut decoder = flate2::read::ZlibDecoder::new(payload);
            let mut inflated: Vec<u8> = Vec::new();
            decoder
                .read_to_end(&mut inflated)
                .map_err(|_| SwfOpenException::new("Invalid compressed SWF data"))?;
            inflated.truncate(payload_limit);
            out.extend_from_slice(&inflated);
            header.compression = SwfCompression::Zlib;
        }
        b'c' | b'z' | b'f' => {
            // Harman-encrypted: decrypt switch (deferred).
            return Err(SwfOpenException::new(&app_resources::translate(
                "error.swf.decryptionProblem",
            )));
        }
        b'Z' | b'A' => {
            // ZWS / ABC LZMA (decoder port pending).
            return Err(SwfOpenException::new("LZMA decompression not supported"));
        }
        _ => {
            // FWS / GFX default branch.
            if !allow_uncompressed {
                return Err(SwfOpenException::new("SWF is not compressed"));
            }
            let take = payload_limit.min(payload.len());
            out.extend_from_slice(&payload[..take]);
        }
    }
    Ok((header, out))
}
