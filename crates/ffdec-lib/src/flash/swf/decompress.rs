// SPDX-License-Identifier: LGPL-3.0-or-later
//! `SWF.getHeaderBytes` + `SWF.decompress`
//! (see `super` module doc for the split).
//!
//! Documented deviations: LZMA (`ZWS`/`ABC` and
//! decrypted `zWS`) still errors (decoder
//! pending); Java streams to an output stream
//! (partial output on failure) where the port
//! returns `Result`; the old-GFX re-read hack
//! is not ported.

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

/// ZLib-inflates `payload`, truncating to `limit`
/// bytes (Java `copyStream(inflater, os, limit)`).
fn inflate_limited(payload: &[u8], limit: usize) -> Result<Vec<u8>, SwfOpenException> {
    let mut decoder = flate2::read::ZlibDecoder::new(payload);
    let mut inflated: Vec<u8> = Vec::new();
    decoder
        .read_to_end(&mut inflated)
        .map_err(|_| SwfOpenException::new("Invalid compressed SWF data"))?;
    inflated.truncate(limit);
    Ok(inflated)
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
            let inflated = inflate_limited(payload, payload_limit)?;
            out.extend_from_slice(&inflated);
            header.compression = SwfCompression::Zlib;
        }
        b'c' | b'z' | b'f' => {
            // Harman-encrypted (Java first switch): decrypt, then
            // dispatch on the uppercased signature byte.
            header.encrypted = true;
            let mut hdr: [u8; 8] = data[..8].try_into().unwrap_or_default();
            let decrypted =
                crate::flash::harman::harman_swf_encrypt::decrypt_payload(&mut hdr, payload)
                    .ok_or_else(|| {
                        SwfOpenException::new(&app_resources::translate(
                            "error.swf.decryptionProblem",
                        ))
                    })?;
            match hdr[0] {
                b'C' => {
                    let inflated = inflate_limited(&decrypted, payload_limit)?;
                    out.extend_from_slice(&inflated);
                    header.compression = SwfCompression::Zlib;
                }
                b'Z' => {
                    // Decrypted zWS: LZMA decoding pending.
                    return Err(SwfOpenException::new("LZMA decompression not supported"));
                }
                _ => {
                    if !allow_uncompressed {
                        return Err(SwfOpenException::new("SWF is not compressed"));
                    }
                    let take = payload_limit.min(decrypted.len());
                    out.extend_from_slice(&decrypted[..take]);
                }
            }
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
